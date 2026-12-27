//! Every page of the settings and the welcome in many moments, held against the Python app: where each thing is, what it says, what is read
//! aloud, and how it looks. See migration/sheets.py.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use xenode_cloud::keys;
use xenode_desk::world::Home;
use xenode_fixtures::pictures::Pictures;
use xenode_float::stage::Piece;
use xenode_glass::text;
use xenode_kit::{
    item::{Item, Role},
    layout::Placed,
    paint::segments,
    sheet::{Did, Sheet},
    voice,
};

/// What one thing is: its kind, where it is, and what it says.
fn thing(one: &Placed) -> Vec<(String, [i32; 4], Value)> {
    let r = one.area;
    let place = [r.x, r.y, r.w, r.h];
    let as_one = |kind: &str, says: Value| vec![(kind.to_owned(), place, says)];
    match &one.item {
        Item::Words(one) => {
            let role = match one.role {
                Role::Title => "title",
                Role::Head => "head",
                Role::Text => "text",
                Role::Small => "small",
                Role::Bad => "bad",
            };
            as_one("Words", json!([one.text, role]))
        }
        Item::Button(one) => as_one("Button", json!([one.title, one.about, one.enabled])),
        Item::Switch(one) => as_one("Switch", json!([one.title, one.detail, one.on])),
        Item::Choice(one) => {
            let name = if one.name.is_empty() {
                &one.title
            } else {
                &one.name
            };
            as_one(
                "Choice",
                json!([one.title, one.detail, one.note, one.on, name]),
            )
        }
        Item::Pick(one) => {
            let mut all = as_one("Pick", Value::Null);
            for (n, (title, r)) in one
                .options
                .iter()
                .zip(segments(&one.options, r))
                .enumerate()
            {
                let says = json!([title, format!("{}, {title}", one.name), n == one.now]);
                all.push(("Part".into(), [r.x, r.y, r.w, r.h], says));
            }
            all
        }
        Item::Dot(one) => as_one(
            "Dot",
            json!([xenode_glass::colours::get(&one.set).label, one.on]),
        ),
        Item::Page(one) => as_one("Page", json!([one.title, one.on])),
        Item::Line(one) => as_one("Line", json!([one.text, one.hint, one.name])),
        Item::Drop(one) => {
            let now = one
                .now
                .and_then(|n| one.options.get(n))
                .cloned()
                .unwrap_or_default();
            let text = if one.writes { one.text.clone() } else { now };
            as_one("Drop", json!([one.options, text, one.name]))
        }
        Item::Gauge(part) => as_one("Gauge", json!((part * 1000.0).round())),
        Item::Flower(_) => as_one("Flower", Value::Null),
        Item::Steps { .. } => as_one("Steps", Value::Null),
        Item::Point { .. } => as_one("Point", Value::Null),
        Item::Group(_) => as_one("Group", Value::Null),
        _ => Vec::new(),
    }
}

fn theirs(tree: &Value) -> Vec<(String, [i32; 4], Value)> {
    let mut all = Vec::new();
    for one in tree.as_array().into_iter().flatten() {
        let part = |name: &str| one.get(name).cloned().unwrap_or(json!(""));
        let says = match one["kind"].as_str().unwrap_or("") {
            "Words" => json!([part("text"), part("role")]),
            "Button" | "Recorder" => json!([part("title"), part("about"), part("enabled")]),
            "Switch" => json!([part("title"), part("detail"), part("on")]),
            "Choice" => json!([
                part("title"),
                part("detail"),
                part("note"),
                part("on"),
                part("name")
            ]),
            "Part" => json!([part("title"), part("name"), part("on")]),
            "Dot" | "Page" => json!([part("title"), part("on")]),
            "Line" => json!([part("text"), part("hint"), part("name")]),
            "Drop" => json!([part("items"), part("text"), part("name")]),
            "Gauge" => json!((part("part").as_f64().unwrap_or(0.0) * 1000.0).round()),
            "Pick" | "Flower" | "Steps" | "Point" | "Group" => Value::Null,
            _ => continue,
        };
        let kind = part("kind")
            .as_str()
            .unwrap_or("")
            .replace("Recorder", "Button");
        let place = std::array::from_fn(|n| one["at"][n].as_i64().unwrap_or(0) as i32);
        all.push((kind, place, says));
    }
    all
}

/// The desk in the moment that was recorded.
fn moment(one: &Value, ratio: f64) -> Life {
    let mut s = one["s"].clone();
    s["colors"] = one["scheme"].clone();
    let foundry = std::env::temp_dir().join(format!("xenode-foundry-{}.env", std::process::id()));
    if s.get("foundry_env").is_some() {
        s["foundry_env"] = json!(foundry.to_string_lossy());
        let id = "01234567-89ab-cdef-0123-456789abcdef";
        let text = format!(
            "AZURE_TENANT_ID={id}\nAZURE_CLIENT_ID=a\nAZURE_CLIENT_SECRET=b\nAZURE_OPENAI_ENDPOINT=https://example.openai.azure.com/\nAZURE_OPENAI_DEPLOYMENT_LUNA=luna\n"
        );
        std::fs::write(&foundry, text).expect("written");
    }
    let mut life = Life::with(s, 2560, 1440, ratio, |out| {
        out.wishes.dark = one["dark"] == true
    });
    life.desk.theme.dark = one["dark"] == true; // in the recorded moments nobody asks for the look that was chosen
    let world = &one["world"];
    let part = |name: &str| world.get(name).cloned();
    {
        let mut out = life.world.0.borrow_mut();
        out.model = part("model") == Some(json!(true));
        out.reads = part("reads") != Some(json!(false));
        out.starts = part("starts") == Some(json!(true));
        out.homes = part("homes")
            .and_then(|all| all.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|one| Home {
                name: one[0].as_str().unwrap_or("").into(),
                base: one[1].as_str().unwrap_or("").into(),
                models: one[2]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
            })
            .collect();
    }
    let named = |value: Option<Value>| -> Vec<(String, String)> {
        let all = value
            .and_then(|one| one.as_object().cloned())
            .unwrap_or_default();
        all.into_iter()
            .map(|(name, value)| (name, value.as_str().unwrap_or("").to_owned()))
            .collect()
    };
    let notes: String = named(part("settings"))
        .iter()
        .map(|(name, value)| format!("{name}={value}\n"))
        .collect();
    life.write("freefall.env", &notes);
    let files = part("in_file")
        .and_then(|all| all.as_array().cloned())
        .unwrap_or_default();
    let files: String = files
        .iter()
        .map(|one| format!("{}_API_KEY=x\n", one.as_str().unwrap_or("").to_uppercase()))
        .collect();
    life.write(".env.local", &files);
    let mut all = named(part("keys"));
    if part("connected") == Some(json!(true)) {
        all.push(("freefall".into(), "x".into()));
    }
    let all: Vec<(&str, &str)> = all.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    keys::invent(&all);
    let facts = json!({
        "facts": ["Their name is Asha", "Links open in a new tab"],
        "learned": ["Watches films on Example Films"],
        "commands": {"good night": "Mute and lock"},
    });
    life.write("memory.json", &part("memory").unwrap_or(facts).to_string());
    // Written at another time each, so that they stay in their order
    let mut habits = part("habits").unwrap_or(json!([]));
    for (n, one) in habits.as_array_mut().into_iter().flatten().enumerate() {
        one["last"] = json!(100 - n);
    }
    life.write("habits.json", &habits.to_string());
    if let Some(models) = part("catalog") {
        let models: Vec<Value> = models
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| json!({ "id": one }))
            .collect();
        let base = xenode_cloud::endpoint("fireworks", "").expect("an address");
        life.write(
            "logs/cloud-catalog-fireworks.json",
            &json!({"base": base, "models": models}).to_string(),
        );
    }
    let state = part("state")
        .and_then(|one| one.as_str().map(str::to_owned))
        .unwrap_or("Listening".into());
    life.desk.listener.muted = state == "No microphone";
    life.desk.listener.active = state == "No microphone";
    life.desk.listener.state = state;
    life.desk.now += 1.0;
    life.wait(0.0);
    let then = one["then"].as_str().unwrap_or("");
    if then == "code" {
        let link = json!(["key", "ABCD1234", "https://office.example.com/link"]);
        life.world.0.borrow_mut().told.push_back(Ok(link));
        life.desk.connect_pc();
        life.answer();
        life.world.0.borrow_mut().works.clear();
    }
    let searching = then == "searching";
    let did = |life: &mut Life, did: Did| life.desk.window_does(vec![did]);
    match one["page"].as_str() {
        None => {
            let n = one["page"].as_u64().unwrap_or(0) as usize;
            life.desk.open_settings(xenode_desk::settings::PAGES[n].0);
        }
        Some(page) => {
            // It is about the look, not about what listens
            life.desk.listener.wanted = true;
            life.desk.begin_setup();
            life.desk.listener.wanted = false;
            for _ in 0..page[1..].parse::<usize>().expect("a number") {
                let sees = json!({"sight": "pixels", "ms": 100});
                life.world.0.borrow_mut().answers.push_back(Ok(sees));
                life.answer();
                did(&mut life, Did::Press("welcome/next".into()));
                life.answer();
            }
        }
    }
    life.world.0.borrow_mut().answers.clear();
    if searching {
        life.world.0.borrow_mut().works.clear(); // nobody finds anything
    } else {
        life.answer();
    }
    match then {
        "add" => did(&mut life, Did::Pick("ai/who".into(), 1000)),
        "tell" => did(&mut life, Did::Press("ai/refresh".into())),
        "name" => did(&mut life, Did::Pick("calls".into(), 1000)),
        "languages" => did(&mut life, Did::Press("voice/languages".into())),
        _ => life.desk.window_does(vec![]),
    }
    _ = std::fs::remove_file(&foundry);
    life
}

/// Where something is that Tab goes to.
fn stop(sheet: &Sheet, name: &str, part: usize) -> Value {
    let r = match name {
        "close" => sheet.cross(),
        "area" => sheet.view().expect("a part that scrolls").0,
        _ => {
            let one = sheet
                .placed()
                .iter()
                .find(|one| xenode_kit::sheet::id(&one.item) == Some(name))
                .expect("it is there");
            match &one.item {
                Item::Pick(pick) => segments(&pick.options, one.area)[part],
                _ => one.area,
            }
        }
    };
    json!([r.x, r.y, r.w, r.h])
}

fn typeface() {
    if let Ok(file) = std::env::var("XENODE_TYPEFACE") {
        text::typeface(Some(file.into()));
    }
}

#[test]
fn every_page_is_the_same() {
    typeface();
    let mut pictures = Pictures::open("sheets");
    let scenes = pictures.scenes.clone();
    let ratio = std::env::var("XENODE_RATIO")
        .ok()
        .and_then(|one| one.parse().ok())
        .unwrap_or(1.0);
    let only = std::env::var("XENODE_ONLY").unwrap_or_default();
    let (mut wrong, mut things) = (Vec::new(), 0);
    let by_name = |name: &Value| {
        scenes
            .iter()
            .find(|one| one["name"] == *name)
            .expect("it is there")
    };
    for scene in &scenes {
        let name = scene["name"].as_str().unwrap_or("");
        if !name.contains(&only) {
            continue;
        }
        let like = scene.get("like");
        let of = like.map_or(scene, by_name);
        let mut life = moment(of, ratio);
        let scrolled = scene["scrolled"].as_i64().unwrap_or(0) as i32;
        let window = life.desk.window.as_mut().expect("a window");
        window.sheet.scroll = scrolled;
        let sheet = &window.sheet;
        if like.is_none() {
            let mine: Vec<_> = sheet.placed().iter().flat_map(thing).collect();
            let theirs: Vec<_> = theirs(&scene["tree"]);
            things += theirs.len();
            let mut off = 0;
            for n in 0..mine.len().max(theirs.len()) {
                let (a, b) = (mine.get(n), theirs.get(n));
                let same = match (a, b) {
                    // While it asks, “Use this” waits. The recorded one only said so
                    (Some(a), Some(b)) if of["then"] == "tell" && a.0 == "Button" => {
                        a.0 == b.0 && a.1 == b.1
                    }
                    // Words that are empty: nobody sees how high they are
                    (Some(a), Some(b)) if a.2[0] == "" && a.0 == "Words" => {
                        a.2 == b.2 && a.1[..3] == b.1[..3]
                    }
                    (a, b) => a == b,
                };
                if !same {
                    off += 1;
                    if off <= 3 {
                        wrong.push(format!(
                            "{name}, thing {n}\n     Rust   {a:?}\n     Python {b:?}"
                        ));
                    }
                }
            }
            let (view, high) = sheet.view().expect("a part that scrolls");
            let scroll = json!([(high - view.h).max(0), view.h, high > view.h]);
            if scroll != scene["scroll"] {
                wrong.push(format!(
                    "{name}: it scrolls {scroll}, and not {}",
                    scene["scroll"]
                ));
            }
            let mine: Vec<Value> = sheet
                .stops()
                .iter()
                .map(|(name, part)| stop(sheet, name, *part))
                .collect();
            let theirs: Vec<Value> = scene["stops"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|one| json!(one.as_array().expect("a place")[1..]))
                .collect();
            if mine != theirs && of["then"] != "tell" {
                wrong.push(format!(
                    "{name}, the way of Tab\n     Rust   {}\n     Python {}",
                    json!(mine),
                    scene["stops"]
                ));
            }
            let choices: Vec<Value> = voice::choices(sheet)
                .iter()
                .map(|one| json!([one.name, one.long]))
                .collect();
            let mine = [
                json!(life.desk.window_told().0),
                json!(life.desk.window_told().1),
                json!(choices),
            ];
            for (mine, what) in mine.into_iter().zip(["intro", "read", "choices"]) {
                if mine != scene[what] && of["then"] != "tell" {
                    wrong.push(format!(
                        "{name}, {what}\n     Rust   {mine}\n     Python {}",
                        scene[what]
                    ));
                }
            }
        }
        if scene.get("cell").is_some() {
            life.wait(0.0);
            let picture = life.stage.picture(Piece::Sheet).expect("a picture");
            pictures.check(scene, &picture.dots, 1.0);
        }
    }
    println!(
        "{things} things on {} moments, {} differences",
        scenes.len(),
        wrong.len()
    );
    for one in wrong.iter().take(12) {
        println!("{}", one.chars().take(900).collect::<String>());
    }
    pictures.over();
    assert!(wrong.is_empty(), "{} things are different", wrong.len());
}
