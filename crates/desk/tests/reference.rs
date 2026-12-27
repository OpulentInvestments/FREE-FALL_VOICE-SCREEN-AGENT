//! The pictures that the Python app has made of itself for this port, drawn once more by this app: the same windows, the same words, twice as
//! large as on a normal screen. They are no part of the repository. So this only works with `XENODE_REFERENCE` set to their folder, and with
//! `XENODE_SHOW_IN` set to the folder for ours. See migration/beside.py.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use std::path::PathBuf;
use xenode_desk::settings::PAGES;
use xenode_fixtures::pictures::{self, Dot, read, write};
use xenode_float::{
    caption::{Caption, Spot, There},
    field::{Field, Shape},
    pill::{Around, Pill},
    stage::{Monitor, Piece},
};
use xenode_glass::{
    Point, area, colours,
    look::Mood,
    paint::{Canvas, Painter, Picture},
    text,
};
use xenode_kit::sheet::Did;

const MODEL: &str = "accounts/fireworks/models/deepseek-v4p1-flash-1214";
/// What lies behind all of them.
const GROUND: [u32; 3] = [0x6f, 0x7f, 0x95];
/// After so many seconds the blossom moves as before.
const ROUND: f64 = 40.0 * std::f64::consts::PI;

fn on_ground(dots: &[u32]) -> Vec<Dot> {
    pictures::on_ground(dots, GROUND)
}

/// The time at which it looks most like the other one.
fn moment(theirs: &[Dot], mut draw: impl FnMut(f64) -> Vec<Dot>) -> f64 {
    let (mut best, mut time) = (u64::MAX, ROUND / 2.0);
    for (step, many) in [
        (0.25, (ROUND / 0.5) as i32),
        (0.05, 6),
        (0.01, 6),
        (0.002, 6),
    ] {
        let middle = time;
        for n in -many..=many {
            let now = middle + n as f64 * step;
            let gap = pictures::far(&draw(now), theirs);
            if gap < best {
                (best, time) = (gap, now);
            }
        }
    }
    time
}

struct Folder(PathBuf, PathBuf);

impl Folder {
    fn theirs(&self, name: &str) -> (usize, Vec<Dot>) {
        read(&self.0.join(format!("{name}.png")).to_string_lossy())
    }

    fn keep(&self, name: &str, wide: u32, dots: &[Dot]) {
        assert_eq!(
            (wide as usize, dots.len()),
            {
                let theirs = self.theirs(name);
                (theirs.0, theirs.1.len())
            },
            "{name}: its size"
        );
        write(self.1.join(format!("{name}.png")), wide as usize, dots);
    }
}

fn desk(dark: bool, first: bool) -> Life {
    let s = json!({
        "called": "Nova", "colors": "lavender", "look": if dark { "dark" } else { "light" },
        "cloud_provider": "fireworks", "cloud_models": {"fireworks": MODEL},
        "sight": {format!("fireworks|{MODEL}"): "pixels"},
        "ear_server": "sarvam", "ear_far": true, "speech": "ta", "speech_auto": true, "talk_key": 74, "pause": 0,
        "caption_size": 15,
    });
    let mut life = Life::with(s, 5120, 2880, 2.0, |out| {
        (out.wishes.dark, out.wishes.reduce, out.model) = (dark, false, true);
    });
    life.desk.theme.dark = dark;
    life.write("freefall.env", "FREEFALL_PAID_PLAN=1\n");
    life.write(".env.local", "FIREWORKS_API_KEY=x\n");
    let facts = json!({
        "facts": ["Their name is Asha", "Links open in a new tab"],
        "learned": ["Watches films on Example Films"],
        "commands": {},
    });
    life.write("memory.json", &facts.to_string());
    life.desk.now += 1.0;
    if first {
        life.desk.listener.wanted = true;
        life.desk.begin_setup();
        life.desk.listener.wanted = false;
        life.desk.listener.state = "Getting ready…".into();
    }
    life
}

fn sheet(life: &mut Life) -> Picture {
    life.wait(0.0);
    life.stage.picture(Piece::Sheet).expect("a picture")
}

fn windows(folder: &Folder, dark: bool) {
    let look = if dark { "dark" } else { "light" };
    for (n, page) in PAGES.iter().enumerate() {
        let mut life = desk(dark, false);
        life.desk.open_settings(page.0);
        life.answer();
        let picture = sheet(&mut life);
        let title = page.0.replace(' ', "-");
        let name = format!("settings-{look}-{}-{title}", n + 1);
        folder.keep(&name, picture.wide, &on_ground(&picture.dots));
    }
    let mut life = desk(dark, true);
    for n in 1..=3 {
        let name = format!("welcome-{look}-{n}");
        if n == 1 {
            // The large blossom moves all the time
            let theirs = folder.theirs(&name).1;
            let mut draw = |now: f64| {
                // Time only goes on. After a round the same moment comes again
                let past = ((life.desk.now + 1.0 - now) / ROUND).ceil();
                life.desk.now = now + past * ROUND;
                on_ground(&sheet(&mut life).dots)
            };
            let now = moment(&theirs, &mut draw);
            let dots = draw(now);
            folder.keep(&name, 1320, &dots);
            continue;
        }
        let sees = json!({"sight": "pixels", "ms": 100});
        life.world.0.borrow_mut().answers.push_back(Ok(sees));
        life.answer();
        life.desk
            .window_does(vec![Did::Press("welcome/next".into())]);
        life.answer();
        let picture = sheet(&mut life);
        folder.keep(&name, picture.wide, &on_ground(&picture.dots));
    }
}

/// The screen of Qt when it only draws in memory.
fn screen() -> Monitor {
    Monitor {
        area: area(0, 0, 800, 800),
        work: area(0, 0, 800, 800),
        ratio: 1.0,
    }
}

fn paint(wide: i32, high: i32, ratio: f64, draw: impl FnOnce(&mut Painter)) -> Vec<u32> {
    let mut canvas = Canvas::new(wide * ratio as i32, high * ratio as i32).expect("a canvas");
    let all = canvas.whole();
    canvas.paint(all, ratio, draw);
    canvas.dots().to_vec()
}

/// In memory Qt takes the window itself for what lies under the glass: 14 x 4 dots of it, without what lies around.
fn under(pill: &Pill, how: &Around, now: f64) -> Picture {
    let (wide, high) = (pill.area.w, pill.area.h);
    let dots = paint(wide, high, 1.0, |p| pill.draw(p, now, how));
    let r = pill.below().moved(-pill.area.x, -pill.area.y);
    let mut small = Vec::new();
    for y in 0..4 {
        for x in 0..14 {
            // The mean of all that lies in this part, with the share of those at its edge
            let edges = |n: i32, all: i32, many: i32| {
                (
                    n as f64 * all as f64 / many as f64,
                    (n + 1) as f64 * all as f64 / many as f64,
                )
            };
            let ((left, right), (top, end)) = (edges(x, r.w, 14), edges(y, r.h, 4));
            let (mut sum, mut weight) = ([0.0f64; 4], 0.0);
            for b in top as i32..end.ceil() as i32 {
                for a in left as i32..right.ceil() as i32 {
                    let share = |n: i32, from: f64, to: f64| {
                        (to.min(n as f64 + 1.0) - from.max(n as f64)).max(0.0)
                    };
                    let part = share(a, left, right) * share(b, top, end);
                    let dot = dots[((r.y + b) * wide + r.x + a) as usize];
                    for (n, one) in sum.iter_mut().enumerate() {
                        *one += part * (dot >> (24 - 8 * n) & 255) as f64;
                    }
                    weight += part;
                }
            }
            small.push(
                sum.iter()
                    .fold(0, |all, one| all << 8 | (one / weight).round() as u32),
            );
        }
    }
    Picture {
        wide: 14,
        high: 4,
        dots: small,
    }
}

fn pills(folder: &Folder) {
    let how = Around {
        set: colours::DEFAULT,
        reduce: false,
        field: None,
        covered: false,
        button: false,
        resting: false,
        out: false,
    };
    for (name, words, mood) in [
        ("listening", "Listening", Mood::Listening),
        ("hearing", "Open my calendar and", Mood::Hearing),
        ("working", "Clicking Save", Mood::Working),
        ("waiting", "Waiting for you", Mood::Waiting),
        ("asleep", "Asleep", Mood::Asleep),
        ("error", "No internet", Mood::Error),
    ] {
        let name = format!("pill-{name}");
        let mut pill = Pill::default();
        pill.scale(screen());
        pill.place(screen());
        pill.say(words, Some(mood), -1000.0);
        pill.wide = pill.aim;
        for _ in 0..3 {
            pill.behind = Some(under(&pill, &how, 0.0));
        }
        let (wide, high) = (pill.area.w, pill.area.h);
        let draw = |now: f64| on_ground(&paint(wide, high, 2.0, |p| pill.draw(p, now, &how)));
        let now = moment(&folder.theirs(&name).1, draw);
        folder.keep(&name, wide as u32 * 2, &draw(now));
    }
}

fn fields(folder: &Folder) {
    for (name, shape) in [
        ("rest", Shape::Rest),
        ("open", Shape::Open),
        ("ask", Shape::Ask),
    ] {
        let mut pill = Pill::default();
        pill.scale(screen());
        pill.place(screen());
        let mut field = Field::new();
        field.fit(pill.k, pill.area, 0.0);
        let before = std::mem::replace(&mut field.shape, shape);
        field.go(before, pill.pill(), 0.0);
        field.jump();
        field.follow();
        let (wide, high) = (field.area.w, field.area.h);
        let dots = paint(wide, high, 2.0, |p| {
            field.draw(p, 10.0, 0.0, colours::DEFAULT)
        });
        folder.keep(&format!("field-{name}"), wide as u32 * 2, &on_ground(&dots));
    }
}

fn answers(folder: &Folder) {
    let long = "Barcelona has two matches. ".repeat(9);
    let list = ["1. Example one", "2. Example two", "3. Example three"];
    for (name, lines, many) in [
        (
            "short",
            &["Saved for Thursday, 21 January at 1:30 AM."][..],
            false,
        ),
        ("long", &[long.as_str()][..], false),
        ("list", &list[..], true),
    ] {
        let mut caption = Caption::new();
        caption.tune(15.0, Spot::Top);
        let there = There {
            screen: screen(),
            pointer: Point::default(),
            asks: false,
        };
        caption.present(lines, many, true, there, 0.0);
        let (wide, high) = (caption.area.w, caption.area.h);
        let dots = paint(wide, high, 2.0, |p| caption.draw(p, 1.9, false));
        folder.keep(
            &format!("answer-{name}"),
            wide as u32 * 2,
            &on_ground(&dots),
        );
    }
}

#[test]
fn the_same_pictures_once_more() {
    let place = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let (Some(theirs), Some(mine)) = (place("XENODE_REFERENCE"), place("XENODE_SHOW_IN")) else {
        return;
    };
    text::typeface(place("XENODE_TYPEFACE"));
    std::fs::create_dir_all(&mine).expect("a folder");
    let folder = Folder(theirs, mine);
    let only: Value = std::env::var("XENODE_ONLY").unwrap_or_default().into();
    let wanted = |name: &str| only == "" || only == name;
    if wanted("small") {
        pills(&folder);
        fields(&folder);
        answers(&folder);
    }
    if wanted("dark") {
        windows(&folder, true);
    }
    if wanted("light") {
        windows(&folder, false);
    }
}
