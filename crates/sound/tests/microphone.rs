//! The microphone without the sound of the loudspeaker. Invented ways to it, and an invented Windows below them; nothing is recorded.
#![cfg(windows)]

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};
use xenode_sound::{
    Problem,
    microphone::{CHUNK, Kind, Microphone, Old, Way},
    samples,
};

fn tone(level: i16, frames: usize) -> Vec<u8> {
    let one = [level.to_le_bytes(), (-level).to_le_bytes()].concat();
    one.repeat(CHUNK / 4 * frames)
}

#[derive(Default)]
struct Room {
    coming: RefCell<BTreeMap<Kind, Vec<u8>>>,
    closed: RefCell<Vec<Kind>>,
    plays: Cell<bool>,
    off: Cell<bool>,
}

struct Pretend(Rc<Room>, Kind);

impl Way for Pretend {
    fn read(&mut self) -> Result<Vec<u8>, Problem> {
        let all = self.0.coming.borrow_mut().remove(&self.1);
        Ok(all.unwrap_or_default())
    }
    fn muted(&mut self) -> Result<bool, Problem> {
        Ok(self.0.off.get())
    }
}

impl Drop for Pretend {
    fn drop(&mut self) {
        self.0.closed.borrow_mut().push(self.1);
    }
}

struct Ancient;

impl Old for Ancient {
    fn read(&mut self, _: bool) -> Result<Vec<u8>, Problem> {
        Ok(b"old".to_vec())
    }
    fn silent(&self) -> f64 {
        3.0
    }
}

struct Life {
    room: Rc<Room>,
    mic: Microphone,
    now: f64,
}

impl Life {
    fn new() -> Life {
        let room = Rc::<Room>::default();
        let (one, two) = (room.clone(), room.clone());
        let mic = Microphone::with(
            move |kind| Ok(Box::new(Pretend(one.clone(), kind))),
            move || two.plays.get(),
            || Err(Problem::new("nobody needs the old way")),
        );
        Life {
            room,
            mic: mic.expect("a microphone"),
            now: 100.0,
        }
    }

    fn hear_after(&mut self, usual: &[u8], cleaned: &[u8], after: f64) -> Vec<u8> {
        self.now += after;
        let mut coming = self.room.coming.borrow_mut();
        coming.insert(Kind::Ordinary, usual.to_vec());
        coming.insert(Kind::Speech, cleaned.to_vec());
        drop(coming);
        self.mic.read(self.now, false).expect("sound")
    }

    fn hear(&mut self, usual: &[u8], cleaned: &[u8]) -> Vec<u8> {
        self.hear_after(usual, cleaned, 0.3)
    }
}

#[test]
fn in_a_quiet_room_nothing_is_changed() {
    assert_eq!(
        Life::new().hear(&tone(1000, 3), &tone(900, 3)),
        tone(1000, 3)
    );
}

#[test]
fn while_something_plays_the_cleaned_one_counts() {
    let mut life = Life::new();
    life.room.plays.set(true);
    assert_eq!(life.hear(&tone(5000, 1), &tone(700, 1)), tone(700, 1));
    life.room.plays.set(false);
    let pause = "a pause between two songs, or the end of the echo";
    assert_eq!(
        life.hear_after(&tone(5000, 1), &tone(700, 1), 0.5),
        tone(700, 1),
        "{pause}"
    );
    assert_eq!(
        life.hear_after(&tone(800, 1), &tone(700, 1), 2.0),
        tone(800, 1)
    );
}

#[test]
fn the_voice_stays_as_loud_as_it_was() {
    let mut life = Life::new();
    for _ in 0..5 {
        life.hear(&tone(1000, 1), &tone(4000, 1)); // Windows makes it louder
    }
    life.room.plays.set(true);
    assert_eq!(life.hear(&tone(9000, 1), &tone(4000, 1)), tone(1000, 1));
    let loud = life.hear(&tone(9000, 1), &tone(32000, 1));
    assert_eq!(samples(&loud).max(), Some(8000));
}

#[test]
fn only_whole_frames_of_both() {
    let mut life = Life::new();
    let more = [tone(1000, 2), b"1234".to_vec()].concat();
    assert_eq!(life.hear(&more, &tone(900, 1)), tone(1000, 1));
    assert_eq!(life.hear(b"", &tone(900, 1)), tone(1000, 1));
    assert_eq!(life.mic.inside().0, 4);
}

#[test]
fn one_way_that_stops_makes_nobody_deaf() {
    assert_eq!(Life::new().hear(&tone(1000, 8), b"").len(), 8 * CHUNK);
}

#[test]
fn silence_is_no_muted_microphone() {
    let mut life = Life::new();
    for _ in 0..40 {
        life.hear(&[0; CHUNK], &[0; CHUNK]);
    }
    assert_eq!(life.mic.silent, 0.0);
    life.room.off.set(true);
    for _ in 0..11 {
        life.hear_after(&[0; 10 * CHUNK], &[0; 10 * CHUNK], 1.1);
    }
    assert!(life.mic.silent > 10.0);
}

#[test]
fn a_pc_that_cannot_do_it_listens_as_before() {
    let none = |_| Err(Problem::new("no echo cancellation"));
    let mut mic = Microphone::with(none, || true, || Ok(Box::new(Ancient))).expect("the old way");
    assert_eq!(mic.read(1.0, false), Ok(b"old".to_vec()));
    assert_eq!((mic.silent, mic.cleaning(1.0)), (3.0, false));
    let mut life = Life::new();
    life.room.plays.set(true);
    life.mic.clean = false;
    let off = "it is switched off in the settings";
    assert_eq!(
        life.hear(&tone(5000, 1), &tone(700, 1)),
        tone(5000, 1),
        "{off}"
    );
}

#[test]
fn both_are_closed() {
    let life = Life::new();
    let room = life.room.clone();
    drop(life);
    room.closed.borrow_mut().sort();
    assert_eq!(*room.closed.borrow(), [Kind::Ordinary, Kind::Speech]);
}

#[test]
fn a_second_way_that_fails_closes_the_first() {
    let room = Rc::<Room>::default();
    let one = room.clone();
    let mic = Microphone::with(
        move |kind| match kind {
            Kind::Speech => Ok(Box::new(Pretend(one.clone(), kind)) as Box<dyn Way>),
            Kind::Ordinary => Err(Problem::new("gone")),
        },
        || false,
        || Ok(Box::new(Ancient)),
    );
    assert_eq!(
        mic.expect("the old way").read(1.0, false),
        Ok(b"old".to_vec())
    );
    assert_eq!(*room.closed.borrow(), [Kind::Speech]);
}
