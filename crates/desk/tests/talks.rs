//! Whole conversations: what is said and typed, what a task process tells, and what the desk does and shows after each step. The Python app has had
//! the same ones. See migration/talks.py and migration/talking. `XENODE_TALKS`: a file with others, instead of those that lie here.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};
use xenode_desk::{
    Desk,
    plan::{Ended, Step},
    world::Heard,
};
use xenode_float::{Act, Input, entry::Key, field::Shape, stage::Piece};
use xenode_glass::look::Mood;
use xenode_mind::mind::State;
use xenode_py::Str;
use xenode_secrets::{Login, Look};
use xenode_task::worker::Told;

fn settings(talk: &Value) -> Value {
    let mut all = json!({
        "cloud_provider": "local", "cloud_models": {"local": "model-1"}, "cloud_endpoints": {"local": "http://127.0.0.1:9/v1"},
        "local_direct_tasks": true, "onboarded": true, "called": "Ada", "ear_server": "sarvam",
    });
    for (name, value) in talk["set"].as_object().into_iter().flatten() {
        all[name] = value.clone();
    }
    all
}

fn begin(talk: &Value) -> Life {
    let rows = if talk["rows"].is_array() {
        talk["rows"].clone()
    } else {
        json!([])
    };
    let playing = if talk["playing"].is_array() {
        talk["playing"].clone()
    } else {
        json!([])
    };
    let mut front = json!({
        "hwnd": 42, "title": "Notes", "exe": "notes.exe", "cls": "Notes", "pid": 420, "rect": [0, 0, 1000, 700], "page": "all",
    });
    if talk["exe"].is_string() {
        front["exe"] = talk["exe"].clone();
    }
    for (name, value) in talk["front"].as_object().into_iter().flatten() {
        front[name] = value.clone();
    }
    let mut piece =
        json!({"windows": [front], "pages": {"all": {"rows": rows}}, "playing": playing});
    if let Some(windows) = talk["desk"]["windows"].as_array() {
        // Windows with something in them, each with a page of its own
        piece["pages"] = json!({});
        let mut all = windows.clone();
        for one in &mut all {
            let page = one["hwnd"].to_string();
            piece["pages"][&page] = json!({"rows": one["rows"]});
            one["page"] = page.into();
            one.as_object_mut().expect("a window").remove("rows");
        }
        piece["windows"] = all.into();
        piece["front"] = match talk["desk"]["front"].as_i64() {
            Some(front) => front.into(),
            None if windows.is_empty() => 0.into(),
            None => 42.into(),
        };
        piece["screen"] = json!([0, 0, 1920, 1080]);
        piece["cursor"] = json!([960, 540]);
    }
    let hears = talk["ear"] == true;
    let mut life = Life::with(settings(talk), 1920, 1080, 1.0, |world| {
        (world.hears, world.model) = (hears, talk["model"] == true);
        world.screen = common::screen(piece);
    });
    if let Some(some) = talk["memory"].as_object() {
        let mut data = json!({"facts": [], "commands": {}, "learned": []});
        for (name, value) in some.iter().filter(|one| one.0 != "words") {
            data[name] = value.clone();
        }
        life.write("memory.json", &data.to_string());
        let words = some.get("words").and_then(Value::as_array);
        let words: Vec<&str> = words
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        life.write("words.txt", &words.join("\n"));
    }
    if let Some(words) = talk["words"].as_array() {
        let words: Vec<&str> = words.iter().filter_map(Value::as_str).collect();
        life.write("words.txt", &words.join("\n"));
    }
    if let Some(logins) = talk["logins"].as_array() {
        let folder = life
            .folder
            .join(talk["documents"].as_str().unwrap_or("Documents"));
        std::fs::create_dir_all(&folder).expect("a folder");
        let logins: Vec<Login> = serde_json::from_value(json!(logins)).expect("logins");
        let words = talk["passphrase"].as_str().unwrap_or("");
        let salt = match words {
            "" => xenode_secrets::OPEN,
            _ => std::array::from_fn(|n| n as u8 + 1),
        };
        if !logins.is_empty() {
            let file = xenode_secrets::file();
            xenode_secrets::save(&file, &logins, &opened(words, salt), &salt).expect("saved");
        }
        let mut world = life.world.0.borrow_mut();
        (world.documents, world.phrase) = (folder, words.into());
    }
    let voice = talk["voice"] == true;
    life.stage.0.borrow_mut().front.window = 42;
    let desk = &mut life.desk;
    desk.float.front = 42;
    (desk.listener.active, desk.listener.wanted) = (voice, voice);
    desk.lives();
    if talk["spare"] == true {
        desk.keep_ready();
    }
    let events = life.world.0.borrow().events.clone();
    desk.log.live = true;
    desk.log.paper = Some(Box::new(move |line| {
        events.borrow_mut().push(json!(["log", line]))
    }));
    desk.arrange();
    life.world.0.borrow_mut().trays.clear();
    life.world.0.borrow().events.borrow_mut().clear();
    life
}

/// The key of a passphrase. It takes a while, so it is done once.
fn opened(words: &str, salt: [u8; 16]) -> Vec<u8> {
    type Keys = BTreeMap<(String, [u8; 16]), Vec<u8>>;
    static KNOWN: Mutex<Keys> = Mutex::new(BTreeMap::new());
    if words.is_empty() {
        return vec![];
    }
    let mut known = KNOWN.lock().expect("keys");
    let key = known.entry((words.into(), salt));
    key.or_insert_with(|| xenode_secrets::stretch(words, &salt).to_vec())
        .clone()
}

/// What the page wants, and what lies in the files of the user. False: it is something else.
fn page(life: &mut Life, step: &Value) -> bool {
    let mut world = life.world.0.borrow_mut();
    let all = &step[1];
    match text(step, 0) {
        "page" => {
            let some = |name: &str| all[name].as_str().unwrap_or("").to_owned();
            let many = |name: &str| all[name].as_u64().unwrap_or(0) as usize;
            world.look = all.is_object().then(|| Look {
                place: some("place"),
                why: some("why"),
                passwords: many("passwords"),
                user: all["user"] == true,
                code: all["code"] == true,
                digits: many("digits"),
                filled: all["filled"] == true,
                buttons: serde_json::from_value(all["buttons"].clone()).expect("buttons"),
            });
        }
        "typed" => world.typed = all.as_str().map(str::to_owned),
        "message" => {
            if let Some(win) = world.screen.stage().win_mut(42) {
                win.page.text = all.as_str().unwrap_or(" ").into();
            }
        }
        "phrase" => world.phrase = text(step, 1).into(),
        "locks" => world.screen.stage().shut = *all == true,
        "file" => std::fs::write(xenode_secrets::file(), text(step, 1)).expect("written"),
        "document" => {
            std::fs::write(world.documents.join(text(step, 1)), text(step, 2)).expect("written");
        }
        _ => return false,
    }
    true
}

/// What the file with the logins holds now.
fn kept(life: &Life) -> Value {
    let file = xenode_secrets::file();
    let all = match xenode_secrets::locked(&file) {
        Ok(Some(salt)) if !life.desk.private.is_open() => {
            let key = opened(&life.world.0.borrow().phrase, salt);
            xenode_secrets::load(&file, &key)
        }
        Ok(_) => life.desk.private.kept(),
        Err(why) => Err(why),
    };
    let Ok(all) = all else {
        return json!("closed");
    };
    serde_json::from_str(&xenode_secrets::written(&all)).expect("logins")
}

/// What the windows do. False: it is something else.
fn desk(life: &mut Life, step: &Value) -> bool {
    let world = life.world.0.borrow();
    let mut stage = world.screen.stage();
    let hwnd = step[1].as_i64().unwrap_or(0) as isize;
    match text(step, 0) {
        "rect" => {
            if let Some(win) = stage.win_mut(hwnd) {
                win.told.rect = serde_json::from_value(step[2].clone()).expect("a place");
            }
        }
        "front" => stage.front = hwnd,
        "gone" => stage.wins.retain(|win| win.told.hwnd != hwnd),
        _ => return false,
    }
    true
}

/// What lies over the screen, and what it is for.
fn reached(desk: &Desk) -> Value {
    let boards = desk.float.boards().iter().map(|board| {
        let tags: Vec<Value> = board
            .tags
            .iter()
            .map(|tag| json!([tag.text, tag.rect]))
            .collect();
        json!({
            "area": board.area, "field": board.field, "small": board.field.is_some() && board.small, "mark": board.mark, "tags": tags,
        })
    });
    json!({"on": desk.reach_on(), "boards": boards.collect::<Vec<_>>(), "held": desk.reach.held, "looks": desk.reach.looking})
}

/// What the ear and the microphone do. False: it is something else.
fn ear(life: &mut Life, step: &Value) -> bool {
    let number = life.world.0.borrow().ear;
    let desk = &mut life.desk;
    match text(step, 0) {
        "ear" | "waiting ear" => desk.ear_told(number, Heard::Event(step[1].clone())),
        "garbled" => {
            for _ in 0..step[1].as_u64().unwrap_or(0) {
                desk.ear_told(number, Heard::Garbled);
            }
        }
        "ear dies" | "waiting ear dies" => {
            life.world.0.borrow().ear_lives.set(false);
            desk.ear_told(number, Heard::Ended);
        }
        "toggle" => desk.toggle_microphone(),
        "switch" => desk.toggle_listening(),
        "keep" => {
            desk.listener.keep = true;
            desk.prepare_ear();
        }
        "again" => desk.listen_again(),
        "world" => {
            let mut world = life.world.0.borrow_mut();
            for (name, value) in step[1].as_object().into_iter().flatten() {
                let (on, mut mic) = (value == true, world.mic.borrow_mut());
                match name.as_str() {
                    "broken" => mic.broken = on,
                    "level" => mic.level = value.as_i64().map(|level| level as i16),
                    "silent" => mic.silent = value.as_f64().unwrap_or(0.0),
                    "cleaning" => mic.cleaning = on,
                    other => {
                        drop(mic);
                        match other {
                            "deaf" => world.deaf = on,
                            "full" => world.full.set(on),
                            "prompted" => world.prompted = on,
                            "model" => world.model = on,
                            "desktop" => world.screen.stage().shut = value != "Default",
                            other => panic!("nobody knows {other}"),
                        }
                    }
                }
            }
        }
        "speaks" => life.world.0.borrow_mut().speaks = step[1] == true,
        "first" => desk.setup.on = step[1] == true,
        "asked" => desk.plan.asked = text(step, 1).to_owned(),
        "closes" => {
            desk.closing = true;
            desk.end_ear();
        }
        _ => return false,
    }
    true
}

fn ear_state(life: &Life) -> Value {
    let (desk, world) = (&life.desk, life.world.0.borrow());
    let (l, s, mic) = (&desk.listener, &desk.s, world.mic.borrow());
    let tip = world.trays.last().map_or("Freefall", |one| one.0.as_str());
    json!({
        "kept": l.sound.len(), "sent": world.sent.get(),
        "active": l.active, "wanted": l.wanted, "asleep": l.asleep, "resting": l.resting, "muted": l.muted, "up": l.up, "state": l.state, "slow": l.slow,
        "lost": l.lost > 0.0, "away": l.away > 0.0, "failures": l.failures, "strangers": l.strangers, "echoes": l.echoes, "clean": l.clean, "late": l.late,
        "unheard": l.unheard.len(), "told": l.unheard_told > 0.0, "talks": desk.talking(), "writes": desk.writing(), "tip": tip, "mic": mic.open,
        "filters": mic.open.then_some(mic.clean), "waits": l.spare.is_some(), "took": l.took, "rest": desk.voice.rest, "said": desk.voice.said.len(),
        "speech": s.get("cloud_usage")["daily"]["speech"], "rest_told": s.number("rest_told") as i64, "limit_told": s.text("limit_told"),
    })
}

fn text(step: &Value, n: usize) -> &str {
    step[n].as_str().unwrap_or("")
}

/// `told`: what the task process of the Python app has told in a step in which it was to work.
fn act(life: &mut Life, step: &Value, reported: &mut bool, told: &Value) {
    if life.world.0.borrow().hears && ear(life, step) || desk(life, step) || page(life, step) {
        return;
    }
    let now = life.desk.now;
    let desk = &mut life.desk;
    let number = desk.tasks.job.as_ref().map_or(0, |job| job.number);
    match text(step, 0) {
        "tell" | "end" if number == 0 => {} // no task process was started
        "say" => {
            if !desk.mine(text(step, 1)) {
                desk.hear(text(step, 1), true);
            }
        }
        "type" => desk.run(text(step, 1)),
        "field" => {
            if !(desk.float.field.shape == Shape::Open && desk.float.field.focused) {
                desk.type_something();
            }
            desk.float.field.entry.clear();
            desk.input(Piece::Field, Input::Text(text(step, 1).into()));
            press(desk, Key::Enter);
        }
        "escape" => {
            if desk.float.field.shape == Shape::Open {
                press(desk, Key::Escape);
            }
        }
        "elsewhere" => life.stage.0.borrow_mut().focus = None,
        "esc" => {
            if desk.tasks.job.is_none() {
                desk.float.wipe(now);
            }
            if desk.tasks.confirmation.is_some() {
                desk.act(Act::Refuse);
            }
        }
        "shortcut" => desk.shortcut(step[1].as_u64().unwrap_or(0) as usize),
        "tell" => {
            *reported |= step[1]["ev"] == "result";
            desk.task_told(number, Told::Event(step[1].clone()));
        }
        "end" => {
            let told = Told::Ended {
                code: step[1].as_i64().unwrap_or(0) as i32,
                reported: std::mem::take(reported),
            };
            desk.task_told(number, told);
        }
        "model" => {
            let thought = life
                .world
                .0
                .borrow_mut()
                .thoughts
                .pop_front()
                .expect("a question");
            let answer = if step[1].is_object() {
                let known = ["network", "timeout", "overloaded", "rate_limit"];
                let code = known.into_iter().find(|code| step[1]["code"] == *code);
                let why = step[1]["error"].as_str().unwrap_or("");
                Err(xenode_cloud::Trouble::new(why, code.unwrap_or("")))
            } else {
                let used = json!({"input": 10, "output": 2});
                Ok((
                    text(step, 1).to_owned(),
                    used.as_object().cloned().unwrap_or_default(),
                ))
            };
            let took = if step[2].is_number() {
                step[2].as_f64().unwrap_or(0.0)
            } else {
                0.0
            };
            life.desk
                .answer_came(thought.worker, &thought.event, answer, took);
        }
        "answered" => {
            let came = match step[1]["error"].as_str() {
                Some(why) => Err(why.to_owned()),
                None => Ok(step[1].clone()),
            };
            let held = life.world.0.borrow_mut().held.take().expect("a question");
            *life.world.0.borrow().answer.lock().expect("an answer") = Some(came);
            held()(&mut life.desk);
        }
        "wait" => life.wait(step[1].as_f64().unwrap_or(0.0)),
        "button" => match text(step, 1) {
            "yes" => desk.act(Act::Answer(true)),
            "no" => desk.act(Act::Answer(false)),
            "stop" => desk.stop_task(),
            "emergency" => desk.emergency_stop(),
            "pill" => desk.act(Act::Stopped),
            _ => desk.act(Act::Refuse),
        },
        "talks" => {
            desk.listener.talking_since = if step[1] == true { now } else { 0.0 };
            desk.listener.quiet_since = 0.0;
        }
        "listens" => {
            (desk.listener.active, desk.listener.wanted) = (step[1] == true, step[1] == true)
        }
        "sleeps" => desk.listener.asleep = step[1] == true,
        "heed" => desk.heed(step[1] == true, step[2] == true),
        "set" => {
            desk.s.put(text(step, 1), step[2].clone());
            desk.mode_changed();
        }
        "begin" => {
            desk.plan.opening.clear();
            desk.begin_early(text(step, 1), step[2] == true, step[3] == true);
        }
        "partial" => {
            let (said, paused) = (desk.called.plain(text(step, 1)), step[2] == true);
            desk.begin_early(&said, false, paused);
            desk.dictation_partial(&said, paused);
        }
        "settle" => {
            desk.heed(false, false);
            desk.dictation_settle();
        }
        "work" => {
            for one in told.as_array().into_iter().flatten() {
                desk.task_told(number, Told::Event(one.clone()));
            }
            if told.is_array() {
                let (code, reported) = (0, true);
                desk.task_told(number, Told::Ended { code, reported });
            }
        }
        "editor" => {} // the task process of the Python app writes there
        "local" => {
            let events = life.world.0.borrow().events.clone();
            let then = move |_: &mut Desk, outcome: &Value| {
                events.borrow_mut().push(json!(["then", outcome["status"]]));
            };
            let order = step[3].as_object().cloned().unwrap_or_default();
            let how = |word: &str| step[4] == word || step[5] == word;
            let then: Option<Ended> = (!how("alone")).then_some(Box::new(then));
            desk.local(text(step, 1), text(step, 2), order, !how("later"), then);
        }
        "asks" => {
            let events = life.world.0.borrow().events.clone();
            desk.question(text(step, 1), text(step, 2), move |_, yes| {
                events.borrow_mut().push(json!(["then", yes]));
            });
        }
        "tells" => desk.say(text(step, 1)),
        "note" => desk.note(text(step, 1), text(step, 2), step[3] != false),
        other => panic!("nobody knows {other}"),
    }
    life.queue();
    // Windows tells the field whether it has the keyboard
    let field = &life.desk.float.field;
    let has = life.stage.0.borrow().focus == Some(Piece::Field) && field.shape == Shape::Open;
    if has != field.focused {
        life.desk.input(Piece::Field, Input::Focus(has));
    }
}

/// What the floating pieces leave to the desk, at once and without letting any time go by.
fn acts(desk: &mut Desk) {
    while !desk.float.acts.is_empty() {
        for act in std::mem::take(&mut desk.float.acts) {
            desk.act(act);
        }
    }
}

fn press(desk: &mut Desk, key: Key) {
    let (shift, ctrl) = (false, false);
    desk.input(Piece::Field, Input::Key { key, shift, ctrl });
    acts(desk);
}

fn state(desk: &Desk) -> Value {
    let (plan, float) = (&desk.plan, &desk.float);
    let name = |state: State| serde_json::to_value(state).expect("a state");
    let told = |step: &Step| {
        let what = &step.what;
        let arg = if what.kind == "do" {
            what.arg.head(400)
        } else {
            &what.arg
        };
        json!([what.kind, arg, name(what.state), what.note])
    };
    let active = plan.active().map(|now| now.id);
    let place = plan.steps.iter().position(|one| Some(one.id) == active);
    let look = match float.pill.mood {
        Mood::Working => "working",
        Mood::Hearing => "hearing",
        Mood::Waiting => "waiting",
        Mood::Listening => "listening",
        Mood::Asleep => "asleep",
        Mood::Error => "error",
    };
    let shows = float.caption.visible && float.caption.gone == 0.0;
    json!({
        "shows": if shows { float.caption.text.as_str() } else { "" },
        "pill": [float.pill.words, look],
        "field": match float.field.shape {
            Shape::None => "",
            Shape::Rest => "rest",
            Shape::Open => "open",
            Shape::Ask => "ask",
        },
        "steps": plan.steps.iter().map(told).collect::<Vec<_>>(),
        "active": place,
        "hold": plan.hold, "asked": plan.asked, "over": plan.over, "ignored": plan.ignored, "told": plan.told,
        "title": plan.title, "busy": plan.busy(),
        "before": plan.before.iter().map(|(said, how)| json!([said, how])).collect::<Vec<_>>(),
        "pending": desk.pending.as_ref().map(|one| json!([one.0, one.1])),
        "confirms": desk.tasks.confirmation.as_ref().map(|one| one.summary.clone()),
        "question": desk.own.question.as_ref().map(|one| one.text.clone()),
        "works": desk.tasks.job.is_some(),
        "last": if desk.listener.active { desk.voice.last.as_str() } else { "" },
        "writer": desk.dictation_state(),
        "words": xenode_memory::words(),
    })
}

/// What only some conversations look at.
fn more(life: &Life, now: &mut Value, then: &Value) {
    if then["memory"].is_array() {
        let data = xenode_memory::load();
        let commands: serde_json::Map<String, Value> = data
            .commands
            .into_iter()
            .map(|one| (one.0, one.1.into()))
            .collect();
        now["memory"] = json!([
            {"facts": data.facts, "commands": commands, "learned": data.learned},
            xenode_memory::words()
        ]);
    }
    for name in then["set"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|one| one.0)
    {
        now["set"][name] = life.desk.s.get(name).clone();
    }
    if then["reach"].is_object() {
        now["reach"] = reached(&life.desk);
    }
    if then["secret"].is_array() {
        let p = &life.desk.private;
        now["secret"] = json!([
            life.desk.private_on(),
            p.talks(),
            life.desk.private_hidden(),
            p.prompt(),
            life.desk.private_about_to()
        ]);
        now["kept"] = kept(life);
        now["files"] = json!({});
        let folder = life.world.0.borrow().documents.clone();
        for file in std::fs::read_dir(folder).expect("a folder").flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            now["files"][name] = std::fs::read_to_string(file.path()).expect("text").into();
        }
    }
    if then["said"].is_array() {
        now["said"] = std::mem::take(&mut life.world.0.borrow_mut().spoken).into();
    }
}

/// Without what the clock writes.
fn plain(event: &Value) -> Value {
    let line = event[1].as_str().unwrap_or("");
    if event[0] == "log"
        && (line.starts_with("STEP") || line.starts_with("MODEL") || line.starts_with("ERROR"))
    {
        let line = xenode_py::re!(r"\d+\.\d s").sub("N s", line);
        return json!(["log", line]);
    }
    event.clone()
}

/// The secrets of this talk that stand somewhere else than in the order to the task process on this PC.
fn told(talk: &Value, events: &[Value], now: &Value) -> Vec<String> {
    let secrets = talk["secrets"].as_array().into_iter().flatten();
    let secrets: Vec<String> = secrets
        .filter_map(|one| Some(one.as_str()?.to_lowercase()))
        .collect();
    let orders = |event: &&Value| {
        let step = &event[1]["step"]["kind"];
        !(step == "login" || step == "secret" || event[1]["cmd"] == "secret")
    };
    let mut all: Vec<String> = events
        .iter()
        .filter(orders)
        .map(|event| event.to_string().to_lowercase())
        .collect();
    let mut now = now.clone();
    for own in ["kept", "files"] {
        now[own] = Value::Null; // the sealed file as somebody with the key sees it, and what the user has exported
    }
    all.push(now.to_string().to_lowercase());
    let hits = secrets
        .into_iter()
        .filter(|one| all.iter().any(|text| text.contains(one)));
    hits.collect()
}

/// Whether one of them lies readable in a file that the app has written.
fn lies_about(life: &Life, talk: &Value) -> Vec<String> {
    let mut found = vec![];
    let mut folders = vec![life.folder.clone()];
    let documents = life.world.0.borrow().documents.clone();
    while let Some(folder) = folders.pop() {
        for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = file.path();
            if path.is_dir() {
                if path != documents {
                    folders.push(path);
                }
                continue;
            }
            let bytes = std::fs::read(&path).unwrap_or_default();
            for one in talk["secrets"].as_array().into_iter().flatten() {
                let one = one.as_str().unwrap_or("");
                let wide: Vec<u8> = one.encode_utf16().flat_map(u16::to_le_bytes).collect();
                let has = |some: &[u8]| bytes.windows(some.len()).any(|part| part == some);
                if has(one.as_bytes()) || has(&wide) {
                    found.push(format!("{one} in {}", path.display()));
                }
            }
        }
    }
    found
}

#[test]
fn a_conversation_goes_like_in_python() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures");
    let files: Vec<PathBuf> = match std::env::var("XENODE_TALKS") {
        Ok(file) => vec![file.into()],
        Err(_) => std::fs::read_dir(folder)
            .expect("the fixtures")
            .map(|file| file.expect("a fixture").path())
            .filter(|file| {
                let name = file.file_name().unwrap_or_default();
                name.to_string_lossy().starts_with("talks-")
            })
            .collect(),
    };
    let mut all: Vec<Value> = vec![];
    for file in files {
        let text = std::fs::read_to_string(file).expect("talks");
        all.extend(serde_json::from_str::<Vec<Value>>(&text).expect("talks"));
    }
    assert!(!all.is_empty());
    let only = std::env::var("XENODE_ONLY").unwrap_or_default();
    let (mut wrong, mut many) = (vec![], 0);
    for one in &all {
        let talk = &one["talk"];
        let title = talk["title"].as_str().unwrap_or("");
        if !title.contains(&only) {
            continue;
        }
        many += 1;
        let mut life = begin(talk);
        let (mut reported, mut stands) = (false, serde_json::Map::new());
        for (n, step) in talk["steps"].as_array().expect("steps").iter().enumerate() {
            let screen = life.world.0.borrow().screen.clone();
            let before = screen.log().len();
            act(&mut life, step, &mut reported, &one["log"][n]["told"]);
            let events: Vec<Value> = life
                .world
                .0
                .borrow()
                .events
                .borrow_mut()
                .drain(..)
                .collect();
            let sound = |line: &Value| ["player", "volume"].iter().any(|kind| line[0] == *kind);
            let sounds: Vec<Value> = screen.log()[before..]
                .iter()
                .filter(|line| sound(line))
                .cloned()
                .collect();
            let (mut now, then) = (state(&life.desk), &one["log"][n]);
            // Only what is new was written down
            stands.extend(then["state"].as_object().expect("a state").clone());
            more(&life, &mut now, &json!(stands));
            if talk["ear"] == true {
                for (name, value) in ear_state(&life).as_object().expect("an ear") {
                    now[format!("ear.{name}")] = value.clone();
                }
            }
            let theirs = then["events"].as_array().expect("events");
            let (their_sounds, mut theirs): (Vec<_>, Vec<_>) =
                theirs.iter().cloned().partition(sound);
            // The Rust plan enforces view mode even after an emergency stop (see tests/view.rs).
            // Keep the Python recording intact and check the full refusal on this one divergent turn.
            if title == "the emergency stop works after: View mode."
                && *step == json!(["say", "Open Paint."])
            {
                let refusal = "I only answer questions now. Say “drive mode” first.";
                assert!(theirs.iter().any(|event| event[0] == "question"));
                theirs = vec![
                    json!(["log", "HEARD   Open Paint."]),
                    json!(["log", format!("SAYS    {refusal}")]),
                    json!(["voice", refusal]),
                ];
                for key in ["shows", "told", "last"] {
                    stands.insert(key.into(), refusal.into());
                }
                stands.insert("pill".into(), json!(["Listening", "listening"]));
                stands.insert(
                    "steps".into(),
                    json!([["run", "Open Paint.", "failed", refusal]]),
                );
                stands.insert(
                    "before".into(),
                    json!([["Open Paint.", format!("failed: {refusal}")]]),
                );
                stands.insert("over".into(), true.into());
                stands.insert("works".into(), false.into());
            }
            let mut differ = vec![];
            let lines = |all: &[Value]| {
                let mut all: Vec<Value> = all.iter().map(plain).collect();
                // After a kill keys and buttons are always let go of. Python does that only when the user has said stop
                if let Some(n) = all.iter().position(|one| one[0] == "kill") {
                    let mut at = 0;
                    all.retain(|one| {
                        at += 1;
                        at <= n + 1 || one[0] != "let go"
                    });
                }
                all
            };
            for (what, mine, theirs) in [
                ("events", &events, &theirs),
                ("sounds", &sounds, &their_sounds),
            ] {
                if lines(mine) != lines(theirs) {
                    differ.push(format!(
                        "    {what}\n      Python {}\n      Rust   {}",
                        json!(lines(theirs)),
                        json!(lines(mine))
                    ));
                }
            }
            for (name, value) in &stands {
                // The buttons for yes and no go away with the answer. In Python that takes up to half a second
                let answered = name == "field" && value == "ask" && now[name] != "ask";
                if name == "field" && life.desk.closing {
                    continue; // the app is about to go
                }
                if answered && stands["question"].is_null() && stands["confirms"].is_null() {
                    continue;
                }
                if now[name] != *value {
                    differ.push(format!("    {name}: Python {value}, Rust {}", now[name]));
                }
            }
            for one in told(talk, &events, &now) {
                differ.push(format!("    the secret “{one}” was told"));
            }
            if !differ.is_empty() {
                wrong.push(format!("{title}, step {n} {step}\n{}", differ.join("\n")));
                break; // what comes after it follows from that
            }
        }
        for one in lies_about(&life, talk) {
            wrong.push(format!("{title}: the secret {one}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {many} talks are not the same\n\n{}",
        wrong.len(),
        wrong.join("\n\n")
    );
}
