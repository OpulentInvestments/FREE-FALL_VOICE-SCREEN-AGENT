//! New versions, as the user meets them. Nothing is looked for, brought or installed: the invented world says what came of it.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::json;
use std::collections::VecDeque;
use xenode_desk::world::Found;
use xenode_task::worker::Told;
use xenode_update::{Newest, No};

fn version(number: &str) -> Found {
    Ok(Some(Newest {
        product: "com.example.app".into(),
        version: number.into(),
        file: "setup.exe".into(),
        size: 5,
        sha256: "0".repeat(64),
        news: "It hears you better.".into(),
    }))
}

/// Somebody who has the app for a while, and what is found when it looks.
fn life(found: Option<Found>) -> Life {
    let mut life = Life::new(json!({
        "onboarded": true, "cloud_provider": "local", "local_direct_tasks": true, "cloud_models": {"local": "model-1"},
        "cloud_endpoints": {"local": "http://127.0.0.1:9/v1"},
    }));
    finds(&life, found);
    // Only this part of the app has a clock here: with all of them a day would take minutes
    life.desk.updates_begin();
    life
}

/// The task process has ended.
fn ends(life: &mut Life) {
    let number = life.desk.tasks.job.as_ref().expect("a task").number;
    let over = Told::Ended {
        code: 1,
        reported: false,
    };
    life.desk.task_told(number, over);
}

fn finds(life: &Life, found: Option<Found>) {
    life.world.0.borrow_mut().versions = found.map(|one| VecDeque::from([one]));
}

fn question(life: &Life) -> String {
    let question = life.desk.own.question.as_ref();
    question.map_or(String::new(), |one| one.text.clone())
}

fn installed(life: &Life) -> Vec<String> {
    life.world.0.borrow().installed.clone()
}

#[test]
fn without_an_address_there_is_nothing_of_it() {
    let mut life = life(None);
    life.wait(3.0 * 24.0 * 3600.0);
    assert_eq!(question(&life), "");
    assert!(
        !life.desk.mine("Update yourself"),
        "it goes where every other phrase goes"
    );
}

#[test]
fn it_asks_once_a_day_and_takes_a_no() {
    let mut life = life(Some(version("0.2.0")));
    life.wait(60.0);
    assert_eq!(question(&life), "", "not at once after the start");
    life.wait(70.0);
    let asked = question(&life);
    assert!(
        asked.contains("0.2.0")
            && asked.contains("It hears you better.")
            && asked.contains("Shall I install it?"),
        "{asked}"
    );
    assert!(life.told().contains("0.2.0"), "it is to be read as well");
    assert!(life.desk.mine("No."));
    assert_eq!((question(&life), installed(&life)), (String::new(), vec![]));
    // The next days it does not ask about the same one, and after a week it does
    life.wait(24.0 * 3600.0);
    assert_eq!(question(&life), "");
    life.world.0.borrow_mut().day = "2027-01-03".into();
    life.wait(24.0 * 3600.0);
    assert!(question(&life).contains("0.2.0"));
    life.desk.mine("No.");
    // Another one is another question
    finds(&life, Some(version("0.3.0")));
    life.wait(24.0 * 3600.0);
    assert!(question(&life).contains("0.3.0"));
}

#[test]
fn nobody_answers() {
    let mut life = life(Some(version("0.2.0")));
    life.wait(130.0);
    assert_ne!(question(&life), "");
    life.wait(400.0);
    assert_eq!(
        (question(&life), installed(&life)),
        (String::new(), vec![]),
        "silence is no yes"
    );
}

#[test]
fn after_a_yes_it_is_brought_and_installed() {
    let mut life = life(Some(version("0.2.0")));
    life.wait(130.0);
    assert!(life.desk.mine("Yes."));
    life.wait(0.1);
    assert!(life.told().contains("I close now"), "{}", life.told());
    assert_eq!(
        installed(&life),
        Vec::<String>::new(),
        "that can be read first"
    );
    life.wait(4.0);
    assert_eq!(installed(&life), ["setup.exe 0.2.0"]);
    life.wait(24.0 * 3600.0);
    assert_eq!(installed(&life).len(), 1);
}

#[test]
fn it_waits_for_a_quiet_moment() {
    let mut life = life(Some(version("0.2.0")));
    life.desk.run("Open my mail");
    life.wait(200.0);
    assert_eq!(question(&life), "", "a task runs");
    life.desk.stop_task();
    ends(&mut life);
    life.wait(100.0);
    assert_ne!(question(&life), "");
    // A task that was begun after the yes is not broken off either
    life.world.0.borrow_mut().brought = Ok("other.exe".into());
    life.desk.mine("Yes.");
    life.desk.run("Open my mail");
    life.wait(30.0);
    assert_eq!(installed(&life), Vec::<String>::new());
    life.desk.stop_task();
    ends(&mut life);
    life.wait(100.0);
    assert_eq!(installed(&life), ["other.exe 0.2.0"]);
}

#[test]
fn it_does_not_ask_somebody_who_sleeps() {
    let mut life = life(Some(version("0.2.0")));
    life.desk.listener.asleep = true;
    life.wait(3600.0);
    assert_eq!(question(&life), "");
    life.desk.listener.asleep = false;
    life.wait(70.0);
    assert_ne!(question(&life), "");
}

#[test]
fn something_goes_wrong() {
    for no in [No::Away, No::Other, No::Full, No::Unsigned] {
        let mut life = life(Some(version("0.2.0")));
        life.world.0.borrow_mut().brought = Err(no);
        life.wait(130.0);
        life.desk.mine("Yes.");
        life.wait(10.0);
        assert_eq!(
            life.told(),
            format!("{} Everything is as it was.", no.told())
        );
        assert_eq!(installed(&life), Vec::<String>::new());
    }
    // The file was changed after it had come: the installer is not started
    let mut life = life(Some(version("0.2.0")));
    life.world.0.borrow_mut().installs = Err(No::Other);
    life.wait(130.0);
    life.desk.mine("Yes.");
    life.wait(5.0);
    assert!(life.told().contains("I threw it away"), "{}", life.told());
}

#[test]
fn by_voice() {
    let mut life = life(Some(Ok(None)));
    assert!(life.desk.mine("Is there a new version of Freefall?"));
    life.wait(0.1);
    assert_eq!(
        life.told(),
        format!(
            "There is nothing newer. You have Freefall {}.",
            env!("CARGO_PKG_VERSION")
        )
    );
    finds(&life, Some(Err(No::Away)));
    life.desk.mine("Update yourself");
    life.wait(0.1);
    assert_eq!(life.told(), No::Away.told());
    // Looked for by itself, a trouble is only in the messages
    let before = life.told();
    life.wait(24.0 * 3600.0);
    assert!(life.told() == before || life.told().is_empty());
    // Whoever asks gets the one that they did not want before
    finds(&life, Some(version("0.2.0")));
    life.desk.mine("Update Freefall");
    life.wait(0.1);
    assert!(question(&life).contains("0.2.0"));
    life.desk.mine("No.");
    life.desk.mine("Update Freefall");
    life.wait(0.1);
    assert!(question(&life).contains("0.2.0"));
}

#[test]
fn afterwards_it_says_which_one_it_is() {
    let own = env!("CARGO_PKG_VERSION");
    for (from, told) in [
        ("0.0.9", format!("This is Freefall {own} now.")),
        (own, "could not be installed".to_owned()),
    ] {
        let mut life = Life::new(json!({"onboarded": true}));
        life.write("updates.json", &json!({"from": from}).to_string());
        life.desk.updates_begin();
        life.wait(2.0);
        assert!(life.told().contains(&told), "{}", life.told());
        // Only once
        let kept = xenode_home::read_json(&xenode_home::file("updates.json")).expect("kept");
        assert!(kept["from"].is_null());
    }
}
