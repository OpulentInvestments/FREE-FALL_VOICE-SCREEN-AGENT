//! What the live Python app has written, also as older versions did and broken, comes over, and the crates here read the same out of it as the
//! Python app did. See migration/old_things.py.
#![cfg(windows)]

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};
use xenode_cloud::keys;
use xenode_memory::{self as memory, Data, Kind, habits};
use xenode_moving::{Before, Old, Real, Taken, Thing, sealed, take};

/// The folder of the app is the same for the whole process, so one test goes after the other.
static TURN: Mutex<()> = Mutex::new(());

struct Place {
    folder: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Place {
    fn new(name: &str) -> Place {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let folder =
            std::env::temp_dir().join(format!("xenode-moving-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        keys::invent(&[]); // no key of the user is looked at
        let place = Place {
            folder,
            _turn: turn,
        };
        place.begin();
        place
    }

    /// Nothing is there yet, neither old nor new.
    fn begin(&self) {
        for name in ["old/app", "old/data", "new"] {
            _ = fs::remove_dir_all(self.folder.join(name));
            fs::create_dir_all(self.folder.join(name)).expect("a folder");
        }
        xenode_home::live_in(&self.folder.join("new"));
    }

    fn put(&self, name: &str, content: &Value) {
        let bytes = match content {
            Value::String(text) => text.clone().into_bytes(),
            other => STANDARD
                .decode(other["base64"].as_str().expect("bytes"))
                .expect("bytes"),
        };
        let file = self.folder.join("old").join(name);
        fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
        fs::write(file, bytes).expect("written");
    }

    fn old(&self) -> Old {
        Old {
            app: Some(self.folder.join("old/app")),
            data: vec![self.folder.join("old/data")],
            keys: String::new(),
        }
    }

    /// Every file there with its bytes.
    fn all(&self, below: &str) -> BTreeMap<PathBuf, Vec<u8>> {
        fn read(folder: &Path, all: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for one in fs::read_dir(folder).expect("a folder").flatten() {
                if one.path().is_dir() {
                    read(&one.path(), all);
                } else {
                    all.insert(one.path(), fs::read(one.path()).expect("a file"));
                }
            }
        }
        let mut all = BTreeMap::new();
        read(&self.folder.join(below), &mut all);
        all
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.folder);
    }
}

fn remembered(data: &Data) -> Value {
    let commands: serde_json::Map<String, Value> = data
        .commands
        .iter()
        .map(|one| (one.0.clone(), one.1.clone().into()))
        .collect();
    json!({"facts": data.facts, "commands": commands, "learned": data.learned})
}

/// What must be said to be damaged.
fn damaged(title: &str) -> Vec<Thing> {
    if title == "the notes are no text" {
        return vec![Thing::Keys];
    }
    if !title.ends_with("its copy as well") {
        return vec![];
    }
    ["the settings", "the memory", "the words", "the moves"]
        .iter()
        .zip([Thing::Settings, Thing::Memory, Thing::Words, Thing::Moves])
        .filter(|one| title.starts_with(one.0))
        .map(|one| one.1)
        .collect()
}

#[test]
fn what_the_live_app_has_written_is_known_here() {
    let place = Place::new("scenes");
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures/old-things.json");
    let text = fs::read_to_string(file).expect("the scenes");
    let all: Vec<Value> = serde_json::from_str(&text).expect("the scenes");
    assert!(all.len() > 30);
    for scene in &all {
        let title = scene["title"].as_str().expect("a title");
        place.begin();
        for (name, content) in scene["files"].as_object().expect("files") {
            place.put(name, content);
        }
        let before = place.all("old");
        let taken = take(&place.old(), "");
        assert_eq!(taken.broken, damaged(title), "{title}");
        let knows = &scene["knows"];
        let words = knows["memory"].clone();
        // An empty one of Python has no place for what it learned, when the file had none
        let theirs = json!({
            "facts": words["facts"], "commands": words["commands"],
            "learned": if words["learned"].is_array() { words["learned"].clone() } else { json!([]) },
        });
        assert_eq!(remembered(&memory::load()), theirs, "{title}");
        assert_eq!(json!(memory::words()), knows["words"], "{title}");
        let mut moves = knows["habits"].clone();
        if title == "the moves broke off in the middle, its copy is good" {
            // The Python app forgets them. The copy still has them, so nothing is lost here
            assert_eq!(moves, json!([]));
            moves =
                serde_json::from_str(scene["files"]["data/habits.bak"].as_str().expect("a copy"))
                    .expect("moves");
        }
        assert_eq!(json!(habits::load()), moves, "{title}");
        for (name, value) in knows["names"].as_object().expect("names") {
            assert_eq!(json!(xenode_home::setting(name)), *value, "{title}: {name}");
        }
        for (name, value) in knows["keys"].as_object().expect("keys") {
            assert_eq!(
                json!(xenode_home::key_in_file(name)),
                *value,
                "{title}: {name}"
            );
        }
        assert_eq!(
            place.all("old"),
            before,
            "{title}: the old app is as it was"
        );

        // Once more: nothing is new, and nothing changes
        let here = place.all("new");
        let again = take(&place.old(), "");
        assert_eq!((again.new, again.broken), (vec![], taken.broken), "{title}");
        assert_eq!(place.all("new"), here, "{title}");
    }
}

fn logins() -> Vec<Value> {
    vec![
        json!({"place": "https://shop.example", "name": "", "user": "asha.rao", "password": "Tr0mbone", "totp": "", "old": "", "also": [], "changed": 0, "id": "0a1b2c3d"}),
        json!({"place": "https://mail.example", "name": "work", "user": "ravi", "password": "ஆறு", "totp": "", "old": "", "also": [], "changed": 0, "id": "11223344"}),
    ]
}

fn here() -> Vec<Value> {
    sealed::looked(&fs::read(xenode_home::file("logins.bin")).expect("logins"))
        .expect("in order")
        .expect("open")
}

#[test]
fn what_is_here_already_stays() {
    let place = Place::new("both");
    // Here
    assert_eq!(memory::add(Kind::Fact, &["My name is Asha Rao"]), "");
    assert_eq!(memory::add(Kind::Fact, &["I like tea"]), "");
    assert_eq!(
        memory::add(Kind::Command, &["good morning", "open the news"]),
        ""
    );
    assert_eq!(memory::add(Kind::Word, &["CHITTI"]), "");
    let mine = json!({"place": "a", "code": "click(1)", "size": [10, 10], "last": 50, "runs": 7});
    habits::save(vec![mine.clone()]);
    fs::write(xenode_home::file(".env.local"), "ACME_API_KEY=mine").expect("written");
    let own = json!({"place": "https://shop.example", "user": "asha.rao", "password": "newer", "id": "99999999"});
    let sealed = sealed::made(std::slice::from_ref(&own)).expect("sealed");
    fs::write(xenode_home::file("logins.bin"), sealed).expect("written");
    // There
    let old = json!({
        "facts": ["my name is asha rao.", "I live in Madurai"], "learned": ["I like tea", "Mum is Meena"],
        "commands": {"good morning": "open my mail", "work time": "open Notepad", "open the news": "open Paint", "day one": "good morning"},
    });
    place.put("data/memory.json", &old.to_string().into());
    place.put("data/words.txt", &"Chitti\nMadurai".into());
    let old = json!([
        {"place": "a", "code": "click(2)", "size": [10, 10], "last": 90},
        {"place": "a", "code": "click(3)", "size": [20, 10], "last": 40},
        {"place": "b", "code": "", "tale": "it took two tries", "last": 60},
    ]);
    place.put("data/habits.json", &old.to_string().into());
    place.put(
        "app/.env.local",
        &"# mine\nACME_API_KEY=old\nOTHER_API_KEY=other\n".into(),
    );
    let file = place.folder.join("old/data/logins.bin");
    fs::write(file, sealed::made(&logins()).expect("sealed")).expect("written");

    let taken = take(&place.old(), "");
    assert_eq!(
        taken.new,
        [
            (Thing::Keys, 1),
            (Thing::Memory, 3),
            (Thing::Words, 1),
            (Thing::Moves, 2),
            (Thing::Logins, 1),
        ]
    );
    let data = memory::load();
    assert_eq!(
        data.facts,
        ["I live in Madurai", "My name is Asha Rao", "I like tea"],
        "what is here counts as newer"
    );
    assert_eq!(
        data.learned,
        ["Mum is Meena"],
        "the user has said the other one themselves"
    );
    let commands: Vec<&str> = data.commands.iter().map(|one| one.0.as_str()).collect();
    assert_eq!(
        commands,
        ["work time", "good morning"],
        "none that calls another one"
    );
    assert_eq!(data.commands[1].1, "open the news");
    assert_eq!(memory::words(), ["Madurai", "CHITTI"]);
    let moves = habits::load();
    let programs: Vec<&str> = moves
        .iter()
        .filter_map(|one| one["code"].as_str())
        .collect();
    assert_eq!(programs, ["", "click(1)", "click(3)"]);
    assert_eq!(xenode_home::key_in_file("acme").as_deref(), Some("mine"));
    assert_eq!(xenode_home::key_in_file("other").as_deref(), Some("other"));
    let all = here();
    assert_eq!(all, [own, logins()[1].clone()]);
    assert!(take(&place.old(), "").is_empty(), "nothing is left to take");
}

#[test]
fn full_is_full() {
    let place = Place::new("full");
    let many = |word: &str, n: usize| -> Vec<String> {
        (0..n)
            .map(|n| format!("{word} number {n} of all"))
            .collect()
    };
    for one in many("here", 150) {
        assert_eq!(memory::add(Kind::Fact, &[&one]), "");
    }
    for n in 0..50 {
        assert_eq!(memory::add(Kind::Word, &[&format!("Name{n}")]), "");
    }
    let old = json!({"facts": many("there", 100), "commands": {}, "learned": many("learned", 80)});
    place.put("data/memory.json", &old.to_string().into());
    let words: Vec<String> = (0..30).map(|n| format!("Other{n}")).collect();
    place.put("data/words.txt", &words.join("\n").into());
    take(&place.old(), "");
    let data = memory::load();
    assert_eq!((data.facts.len(), data.learned.len()), (200, 60));
    assert_eq!(
        data.facts[0], "there number 50 of all",
        "the last ones come"
    );
    assert_eq!(data.facts[199], "here number 149 of all");
    assert_eq!(
        memory::add(Kind::Fact, &["One more is too much"]),
        memory::FULL
    );
    let words = memory::words();
    assert_eq!(
        (words.len(), words[0].as_str(), words[59].as_str()),
        (60, "Other20", "Name49")
    );
}

#[test]
fn logins_come_as_they_are() {
    let place = Place::new("logins");
    let file = place.folder.join("old/data/logins.bin");
    let own = xenode_home::file("logins.bin");
    let sealed = sealed::made(&logins()).expect("sealed");
    fs::write(&file, &sealed).expect("written");
    assert_eq!(take(&place.old(), "").new, [(Thing::Logins, 2)]);
    assert_eq!(fs::read(&own).expect("logins"), sealed, "byte for byte");
    assert_eq!(here(), logins());

    // Broken ones are left out: too short, another file, changed in the middle, sealed but no logins
    let mut changed = sealed.clone();
    changed[150] ^= 1;
    let other = sealed::made(&[json!({"name": "no place"})]).expect("sealed");
    for bytes in [
        b"".to_vec(),
        b"FFV1".to_vec(),
        [b"FFV2", &sealed[4..]].concat(),
        changed,
        other,
    ] {
        place.begin();
        fs::write(&file, &bytes).expect("written");
        let taken = take(&place.old(), "");
        assert_eq!((taken.new, taken.broken), (vec![], vec![Thing::Logins]));
        assert!(!own.exists());
    }

    // Locked with a passphrase: they come as a whole, or not at all when there are some here already
    let mut locked = sealed.clone();
    locked[4..20].copy_from_slice(&[7; 16]);
    place.begin();
    fs::write(&file, &locked).expect("written");
    assert_eq!(take(&place.old(), "").new, [(Thing::Logins, 1)]);
    assert_eq!(fs::read(&own).expect("logins"), locked);
    assert!(take(&place.old(), "").is_empty());
    fs::write(&own, &sealed).expect("written");
    let taken = take(&place.old(), "");
    assert!(taken.locked && taken.new.is_empty() && taken.told().contains("passphrase"));
    assert_eq!(
        fs::read(&own).expect("logins"),
        sealed,
        "nothing was changed"
    );

    // No logins are no news
    place.begin();
    fs::write(&file, sealed::made(&[]).expect("sealed")).expect("written");
    assert!(take(&place.old(), "").is_empty() && !own.exists());
}

/// With XENODE_OLD_LOGINS: a folder with the file that the live Python app has sealed. What is written here is then opened by that app again.
#[test]
fn logins_of_the_live_app() {
    let Some(folder) = std::env::var_os("XENODE_OLD_LOGINS").map(PathBuf::from) else {
        return println!("left out: there is no file of the live app");
    };
    let place = Place::new("live");
    let old = Old {
        app: None,
        data: vec![folder.clone()],
        keys: String::new(),
    };
    if std::env::var_os("XENODE_OLD_LOCKED").is_some() {
        assert_eq!(take(&old, "").new, [(Thing::Logins, 1)]);
        let same = fs::read(xenode_home::file("logins.bin")).expect("logins")
            == fs::read(folder.join("logins.bin")).expect("logins");
        assert!(same, "byte for byte");
        return;
    }
    let own = sealed::made(&[
        json!({"place": "https://own.example", "name": "", "user": "me", "password": "mine", "totp": "", "old": "", "also": [], "changed": 0, "id": "77777777"}),
    ]);
    fs::write(xenode_home::file("logins.bin"), own.expect("sealed")).expect("written");
    assert_eq!(take(&old, "").new, [(Thing::Logins, 3)]);
    let users: Vec<Value> = here().iter().map(|one| one["user"].clone()).collect();
    assert_eq!(users, ["me", "asha.rao", "ravi@mail.example", ""]);
    fs::create_dir_all(folder.join("joined")).expect("a folder");
    fs::copy(
        xenode_home::file("logins.bin"),
        folder.join("joined/logins.bin"),
    )
    .expect("copied");
    _ = place;
}

#[test]
fn two_folders_with_things_of_the_user() {
    let place = Place::new("aside");
    // Windows had put the files aside when a program from the Store had started the old app
    let local = place.folder.join("local");
    let real = local.join("Old");
    let aside = local.join("Packages/Some.Store_App/LocalCache/Local/Old");
    fs::create_dir_all(local.join("Packages/Another_One/LocalCache/Local")).expect("a folder");
    let facts = |facts: Value| json!({"facts": facts, "commands": {}}).to_string();
    for (folder, facts, at) in [
        (&real, facts(json!(["An old one", "Both have this"])), 1_000),
        (&aside, facts(json!(["both have this", "A new one"])), 2_000),
    ] {
        fs::create_dir_all(folder).expect("a folder");
        let file = folder.join("memory.json");
        fs::write(&file, facts).expect("written");
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000 + at);
        fs::File::options()
            .write(true)
            .open(&file)
            .expect("open")
            .set_modified(at)
            .expect("set");
    }
    let data = xenode_moving::find::data(&local, "Old");
    assert_eq!(data, [aside, real], "the one that was used last");
    let old = Old {
        data,
        ..Old::default()
    };
    assert_eq!(take(&old, "").new, [(Thing::Memory, 3)]);
    assert_eq!(
        memory::load().facts,
        ["An old one", "both have this", "A new one"]
    );
    assert!(xenode_moving::find::data(&local, "Nothing").is_empty());
}

#[test]
fn skills_chosen_files_and_large_parts() {
    let place = Place::new("parts");
    let app = place.folder.join("old/app");
    for (name, text) in [
        ("FreefallDesk.pyw", "the program"),
        ("skills/tidy/SKILL.md", "---\nname: tidy\n---"),
        ("skills/tidy/more/one.txt", "more"),
        ("skills/nothing/readme.txt", "no skill"),
        ("azure/.env", "AZURE_CLIENT_ID=1"),
        ("indic/transcribe.dll", "a library"),
        ("indic/transcribe_cpp/__init__.py", "Python"),
        ("models/one.gguf", "a model"),
        ("whisper/Release/main.exe", "a program"),
        ("ffdesk/desk.py", "Python"),
    ] {
        place.put(&format!("app/{name}"), &text.into());
    }
    let chosen = app.join("azure/.env");
    let settings = json!({"foundry_env": chosen, "onboarded": true});
    place.put("app/desk-settings.json", &settings.to_string().into());
    let old = place.old();
    let taken: Taken = take(&old, "");
    assert_eq!(taken.new, [(Thing::Skills, 1)]);
    let own = xenode_home::folder();
    assert_eq!(
        fs::read_to_string(own.join("skills/tidy/more/one.txt")).expect("a copy"),
        "more"
    );
    assert!(!own.join("skills/nothing").exists());
    // The chosen file lay in the folder of the old app, and that may be gone one day
    let now = PathBuf::from(taken.settings["foundry_env"].as_str().expect("a file"));
    assert_eq!(now, own.join("foundry-env"));
    assert_eq!(
        fs::read_to_string(now).expect("a copy"),
        "AZURE_CLIENT_ID=1"
    );

    // The large parts are used from there at once
    let library = xenode_home::part("indic/transcribe.dll");
    assert_eq!(library, Some(app.join("indic/transcribe.dll")));
    let real = Real::invented(place.folder.join("old"));
    assert_eq!(
        real.borrowed(&old),
        "a library".len() as u64 + "a model".len() as u64
    );
    real.bring(&old).expect("copied");
    assert_eq!(real.borrowed(&old), 0);
    assert_eq!(
        xenode_home::part("indic/transcribe.dll"),
        Some(own.join("indic/transcribe.dll"))
    );
    assert!(!own.join("indic/transcribe_cpp").exists() && !own.join("whisper").exists());
    // The user deletes the old folder: everything is still there
    fs::remove_dir_all(&app).expect("removed");
    assert_eq!(
        fs::read_to_string(own.join("models/one.gguf")).expect("a copy"),
        "a model"
    );
    real.bring(&old).expect("there is nothing left to do");
    assert_eq!(
        take(
            &Old {
                app: Some(app),
                ..old
            },
            ""
        )
        .told(),
        ""
    );
}

#[test]
fn a_file_elsewhere_stays_where_it_is() {
    let place = Place::new("elsewhere");
    let chosen = place.folder.join("azure.env");
    fs::write(&chosen, "AZURE_CLIENT_ID=1").expect("written");
    let settings = json!({"foundry_env": chosen}).to_string();
    place.put("app/desk-settings.json", &settings.into());
    assert_eq!(
        take(&place.old(), "").settings["foundry_env"],
        json!(chosen)
    );
}
