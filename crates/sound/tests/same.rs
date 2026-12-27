//! The microphone, the words that mean “stop”, what is made of the words of the speech model, and the rules for the recogniser of Windows: the
//! same as in Python. See migration/groups/sound.py. Nothing is heard here.
#![cfg(windows)]

use serde_json::{Value, json};
use std::{cell::RefCell, collections::BTreeMap, path::PathBuf, rc::Rc};
use xenode_fixtures::{Fixtures, sha256};
use xenode_mind::called::Called;
use xenode_sound::{
    Problem, grammar, indic,
    microphone::{Kind, Microphone, Way},
    speech,
    windows::{self, rules},
};

fn texts(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(|one| Some(one.as_str()?.to_owned()))
        .collect()
}

fn number(value: &Value) -> i64 {
    value.as_i64().expect("a number")
}

/// `[bytes, how loud, seed]`: the same sound as in Python.
fn noise(some: &Value) -> Vec<u8> {
    let (size, level, mut x) = (
        number(&some[0]) as usize,
        number(&some[1]),
        number(&some[2]),
    );
    let mut out = Vec::with_capacity(size + 1);
    for _ in 0..size / 2 {
        x = (x * 1_103_515_245 + 12345) & 0x7fff_ffff;
        let v = (x >> 12) % (2 * level + 1) - level;
        out.extend((v as i16).to_le_bytes());
    }
    out.resize(size, 0);
    out
}

#[derive(Default)]
struct Room {
    coming: BTreeMap<Kind, Vec<u8>>,
    plays: bool,
    off: bool,
}

struct Pretend(Rc<RefCell<Room>>, Kind);

impl Way for Pretend {
    fn read(&mut self) -> Result<Vec<u8>, Problem> {
        Ok(self
            .0
            .borrow_mut()
            .coming
            .remove(&self.1)
            .unwrap_or_default())
    }
    fn muted(&mut self) -> Result<bool, Problem> {
        Ok(self.0.borrow().off)
    }
}

/// `begins`: what the clock shows. The seconds after it are rounded a little differently from there.
fn listen(steps: &Value, begins: &Value) -> Value {
    let room = Rc::<RefCell<Room>>::default();
    let (one, two) = (room.clone(), room.clone());
    let mut mic = Microphone::with(
        move |kind| Ok(Box::new(Pretend(one.clone(), kind))),
        move || two.borrow().plays,
        || Err(Problem::new("never")),
    )
    .expect("a microphone");
    let (mut now, mut out) = (begins.as_f64().expect("a time"), vec![]);
    for step in steps.as_array().expect("steps") {
        now += step["after"].as_f64().expect("seconds");
        {
            let mut room = room.borrow_mut();
            (room.plays, room.off) = (step["plays"] == true, step["off"] == true);
            room.coming.insert(Kind::Ordinary, noise(&step["usual"]));
            room.coming.insert(Kind::Speech, noise(&step["cleaned"]));
        }
        mic.clean = step["clean"] == true;
        let sound = mic.read(now, false).expect("sound");
        let (waits, better, share) = mic.inside();
        out.push(json!([
            sound.len(),
            &sha256(&sound)[..16],
            mic.silent,
            mic.cleaning(now),
            waits,
            better,
            share
        ]));
    }
    out.into()
}

/// One phrase with a model that answers as in Python, when it is asked for the same.
fn read(args: &[Value]) -> Value {
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("own-words.txt");
    std::fs::write(&file, texts(&args[3]).join("\n")).expect("written");
    let (names, apps) = (texts(&args[2]), texts(&args[4]));
    let sound = args[1].as_array().expect("sound");
    let pcm: Vec<u8> = sound.iter().flat_map(noise).collect();
    let mut answers = args[6].as_array().expect("answers").iter();
    let asked = args[5] == true;
    let how = indic::How {
        language: args[0].as_str().unwrap_or(""),
        names: &names,
        words: &file,
        apps: &|| apps.clone(),
        asked: &|| asked,
    };
    let found = indic::read(&pcm, &how, |part| {
        let next = answers.next().ok_or("nobody has asked for this")?;
        let mine = json!([
            part.sound.len(),
            [part.span.0, part.span.1],
            part.language,
            next[3]
        ]);
        assert_eq!(mine, *next);
        Ok::<_, &str>(next[3].as_str().unwrap_or("").to_owned())
    });
    let found = found.expect("words");
    assert!(answers.next().is_none(), "asked too seldom: {args:?}");
    json!([found.text, found.sure, found.latin])
}

fn compiled(name: &str) -> Value {
    let called = Called::new(name);
    let of = |kind: windows::Kind| -> Vec<String> {
        let all = rules(&called, kind).into_iter();
        let hex = |data: Vec<u8>| data.iter().map(|one| format!("{one:02x}")).collect();
        all.map(|rule| hex(grammar::compile(&rule, 1033, 0)))
            .collect()
    };
    json!({"call": of(windows::Kind::Call), "spell": of(windows::Kind::Spell)})
}

#[test]
fn same_as_python() {
    let all = Fixtures::read("sound");
    all.check("speech.stop_phrase", |c| {
        json!(speech::stop_phrase(c.text(0)))
    });
    all.check("indic_ear.written", |c| {
        json!(indic::written(c.text(0), c.arg(1, "all_of_it") == true))
    });
    all.check("indic.named", |c| {
        json!(indic::named(
            c.text(0),
            &texts(c.arg(1, "")),
            &texts(c.arg(2, ""))
        ))
    });
    all.check("indic.read", |c| read(c.args()));
    all.check("microphone.run", |c| listen(c.arg(0, ""), c.arg(1, "")));
    all.check("windows.rules", |c| compiled(c.text(0)));
    all.over();
}
