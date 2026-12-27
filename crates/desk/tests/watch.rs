//! The watcher that starts the app again after a crash or a hang. This program is the invented app as well: it ends as it is told, and writes down
//! what the one before it was doing. After tests/benchmark/test_watch.py.
#![cfg(windows)]

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};
use xenode_desk::{
    AGAIN,
    watch::{Patience, WAS, keep},
};

const APP: &str = "--invented";

/// `lives`: how each one goes, and the last of them for all that follow.
fn app(log: &Path, lives: &[String]) -> i32 {
    let before = fs::read_to_string(log).unwrap_or_default();
    let was = std::env::var(WAS).map_or("None".into(), |was| format!("\u{201c}{was}\u{201d}"));
    fs::write(log, format!("{before}{was}\n")).expect("written");
    let life = lives[before.lines().count().min(lives.len() - 1)].as_str();
    let tell = |text: &str| {
        let mut out = std::io::stdout();
        _ = out.write_all(text.as_bytes());
        _ = out.flush();
    };
    if life != "mute" {
        tell("alive\ndoing Write the letter\n");
    }
    match life {
        "quit" => 0,
        "again" => AGAIN,
        "hang" => {
            sleep(Duration::from_secs(60));
            1
        }
        "long" => {
            for _ in 0..12 {
                sleep(Duration::from_millis(100));
                tell("alive\n");
            }
            0
        }
        "done" => {
            tell("doing\n");
            3
        }
        "mute" => 4,
        _ => 3,
    }
}

/// The last exit code, what each one was told about the one before, and how long it took.
fn lives(all: &[&str]) -> (i32, Vec<String>, Duration) {
    let name = format!("xenode-watch-{}-{}", std::process::id(), all.join("-"));
    let log = std::env::temp_dir().join(&name[..name.len().min(90)]);
    _ = fs::remove_file(&log);
    let own = std::env::current_exe().expect("this program");
    let began = Instant::now();
    let start = || {
        let mut command = Command::new(&own);
        command.arg(APP).arg(&log).args(all);
        command
    };
    let patience = Patience {
        beat: 0.2,
        missed: 4,
        pause: 0.01,
        long: 0.05,
        ..Patience::default()
    };
    let code = keep(start, patience).expect("it starts");
    let told = fs::read_to_string(&log).expect("a log");
    _ = fs::remove_file(&log);
    (
        code,
        told.lines().map(str::to_owned).collect(),
        began.elapsed(),
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|one| one == APP) {
        std::process::exit(app(&PathBuf::from(&args[1]), &args[2..]));
    }
    let letter = "\u{201c}Write the letter\u{201d}";
    let ends = |all: &[&str]| {
        let (code, told, _) = lives(all);
        (code, told)
    };
    let told = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect::<Vec<_>>();
    // Closed by the user it stays closed
    assert_eq!(ends(&["quit"]), (0, told(&["None"])));
    // After a crash it knows what was interrupted, and that nothing was when the task was over before
    assert_eq!(ends(&["crash", "quit"]), (0, told(&["None", letter])));
    assert_eq!(
        ends(&["done", "quit"]),
        (0, told(&["None", "\u{201c}\u{201d}"]))
    );
    // To be started again is no crash
    assert_eq!(ends(&["again", "quit"]), (0, told(&["None", "None"])));
    // A hang is ended
    let (code, starts, took) = lives(&["hang", "quit"]);
    assert_eq!((code, starts.len()), (0, 2));
    assert!(took < Duration::from_secs(5), "{took:?}");
    // A long life is none
    assert_eq!(ends(&["long"]).1, told(&["None"]));
    // After many crashes it waits longer, but goes on
    let tries = Patience::default().tries;
    let mut many = vec!["crash"; tries + 3];
    many.push("quit");
    let (code, starts) = ends(&many);
    assert_eq!((code, starts.len()), (0, tries + 4));
    // One that has never started is not tried again
    assert_eq!(ends(&["mute"]), (4, told(&["None"])));
    println!("the watcher: 8 lives, all as they should be");
}
