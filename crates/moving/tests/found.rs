//! Where the old app is, whether it runs, and whether Windows starts it: with invented names, so that nothing of the user is met.
#![cfg(windows)]

use serde_json::json;
use std::{fs, path::PathBuf};
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::{
            Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyW, RegDeleteTreeW, RegSetKeyValueW},
            Threading::CreateMutexW,
        },
    },
    core::HSTRING,
};
use xenode_cloud::keys;
use xenode_moving::{Before, Nowhere, Old, Real, find::near};

/// A place in the registry that is gone afterwards.
struct Entries(String);

impl Entries {
    fn put(&self, below: &str, name: &str, text: &str) {
        let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let path = HSTRING::from(format!(r"{}\{below}", self.0));
        // SAFETY: the text lives until the call is over, and the size is its own.
        let done = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &path,
                &HSTRING::from(name),
                REG_SZ.0,
                Some(units.as_ptr().cast()),
                size_of_val(units.as_slice()) as u32,
            )
        };
        done.ok().expect("written");
    }
}

impl Drop for Entries {
    fn drop(&mut self) {
        let path = HSTRING::from(self.0.as_str());
        // SAFETY: plain calls for the place that this test has made.
        unsafe {
            _ = RegDeleteTreeW(HKEY_CURRENT_USER, &path);
            _ = RegDeleteKeyW(HKEY_CURRENT_USER, &path);
        }
    }
}

fn program(folder: PathBuf) -> PathBuf {
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("FreefallDesk.pyw"), "").expect("written");
    folder
}

#[test]
fn it_is_found_and_asked() {
    keys::invent(&[]);
    let id = std::process::id();
    let place = std::env::temp_dir().join(format!("xenode-found-{id}"));
    _ = fs::remove_dir_all(&place);
    xenode_home::live_in(&place.join("new"));
    let entries = Entries(format!(r"Software\XenodeTest-{id}"));
    let names = json!({
        "keys": format!("XenodeTest-{id}/cloud/"), "alone": format!("XenodeTestAlone-{id}"), "entry": "Old",
        "run": format!(r"{}\Run", entries.0), "approved": format!(r"{}\Approved", entries.0),
    });
    fs::create_dir_all(place.join("data")).expect("a folder");
    fs::write(place.join("names.json"), names.to_string()).expect("written");
    let real = Real::invented(place.clone());

    // Nothing of it is there
    assert_eq!(
        (real.find(), real.runs(), real.starts()),
        (None, false, false)
    );
    // Only what it has kept about the user
    fs::write(place.join("data/words.txt"), "Chitti").expect("written");
    let found = real.find().expect("something");
    let keys = format!("XenodeTest-{id}/cloud/");
    let only = Old {
        app: None,
        data: vec![place.join("data")],
        keys,
    };
    assert_eq!(found, only);
    // Its folder is known by itself, or by how Windows starts it, or because the user has shown it
    let app = program(place.join("app"));
    assert_eq!(real.find().expect("it").app, Some(app));
    let started = program(place.join("another place"));
    let line = format!(
        r#""C:\p\pythonw.exe" "{}\FreefallDesk.pyw""#,
        started.display()
    );
    entries.put("Run", "Old", &line);
    assert_eq!(real.find().expect("it").app, Some(started));
    let shown = program(place.join("shown"));
    xenode_home::look_in(&shown).expect("written");
    assert_eq!(real.find().expect("it").app, Some(shown));

    // Windows starts it, until it is switched off. Its entry stays
    assert!(real.starts());
    real.rests().expect("switched off");
    assert!(!real.starts());
    assert!(real.find().is_some());

    // It runs as long as somebody has its name
    let name = HSTRING::from(format!("XenodeTestAlone-{id}"));
    // SAFETY: the handle is closed below.
    let mutex = unsafe { CreateMutexW(None, false, &name) }.expect("a name");
    assert!(real.runs());
    // SAFETY: nobody uses it any more.
    unsafe { CloseHandle(mutex) }.expect("closed");
    assert!(!real.runs());
    fs::remove_dir_all(&place).expect("removed");
}

#[test]
fn near_this_program() {
    let place = std::env::temp_dir().join(format!("xenode-near-{}", std::process::id()));
    _ = fs::remove_dir_all(&place);
    let deep = place.join("rewrite/target/release");
    fs::create_dir_all(&deep).expect("a folder");
    assert_eq!(near(&deep), None);
    let beside = program(place.join("FreefallLocal"));
    assert_eq!(near(&deep), Some(beside.clone()));
    assert_eq!(
        near(&beside.join("ffdesk")),
        Some(beside),
        "a folder in it means it as well"
    );
    let above = program(place.join("rewrite"));
    assert_eq!(near(&deep), Some(above), "the nearest one");
    fs::remove_dir_all(&place).expect("removed");
}

#[test]
fn without_one_there_is_nothing_to_do() {
    let old = Old::default();
    assert_eq!(
        (Nowhere.find(), Nowhere.runs(), Nowhere.starts()),
        (None, false, false)
    );
    assert!(Nowhere.take(&old).is_empty() && Nowhere.borrowed(&old) == 0);
    assert!(Nowhere.bring(&old).is_ok() && Nowhere.rests().is_ok());
}

/// Whoever has a folder of their own, as every test has, never meets the app of the user.
#[test]
fn a_test_does_not_meet_the_real_one() {
    let own = std::env::current_exe().expect("a program");
    let mut again = std::process::Command::new(own);
    again.args(["it_is_hidden", "--exact", "--ignored"]);
    again.env("XENODE_HOME", std::env::temp_dir().join("xenode-nobody"));
    assert!(again.output().expect("run").status.success());
}

#[test]
#[ignore = "is started by the test above, with a folder of its own"]
fn it_is_hidden() {
    assert!(std::env::var_os("XENODE_HOME").is_some());
    let real = Real::new();
    assert_eq!(
        (real.find(), real.runs(), real.starts()),
        (None, false, false)
    );
    real.rests().expect("nothing is touched");
}
