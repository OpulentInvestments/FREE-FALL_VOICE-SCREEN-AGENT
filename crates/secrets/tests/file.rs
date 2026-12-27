//! The file itself. Windows really seals it here, but there are only invented logins in it.
#![cfg(windows)]

use std::{fs, io, path::PathBuf, thread, time::Duration};
use xenode_secrets::*;

const SITE: &str = "https://example.com";
const SECRET: &str = "s3cret-Marker";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder =
            std::env::temp_dir().join(format!("xenode-secrets-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        Folder(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("sub").join("logins.bin")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn login(password: &str) -> Login {
    Login {
        password: password.into(),
        ..Login::new(SITE, "asha", token())
    }
}

fn holds(all: &[u8], word: &str) -> bool {
    all.windows(word.len()).any(|some| some == word.as_bytes())
}

#[test]
fn nothing_can_be_read_in_the_file_or_in_a_message_about_it() {
    let folder = Folder::new("read");
    let path = folder.file();
    let one = Login {
        name: "work".into(),
        totp: "ABCDEFGH".into(),
        old: "older-Marker".into(),
        also: vec!["https://login.example.com".into()],
        ..login(SECRET)
    };
    assert_eq!(load(&path, &[]).expect("nothing yet"), []);
    assert_eq!(locked(&path).expect("nothing yet"), None);
    save(&path, std::slice::from_ref(&one), &[], &OPEN).expect("saved");
    assert_eq!(
        load(&path, &[]).expect("opened"),
        std::slice::from_ref(&one)
    );
    let raw = fs::read(&path).expect("a file");
    assert!(raw.starts_with(b"FFV1\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0"));
    for word in [SECRET, "older-Marker", "asha", "example", "ABCDEFGH"] {
        assert!(!holds(&raw, word), "{word}");
    }
    let shown = format!("{one:?}");
    for word in [SECRET, "older-Marker", "asha", "ABCDEFGH"] {
        assert!(!shown.contains(word), "{shown}");
    }
    assert!(shown.contains(SITE), "{shown}");
}

#[test]
fn a_wrong_passphrase_or_a_damaged_file_changes_nothing() {
    let folder = Folder::new("wrong");
    let path = folder.file();
    let salt: [u8; 16] = std::array::from_fn(|_| dice(256) as u8);
    let key = stretch("kilo papa", &salt);
    save(&path, &[login(SECRET)], &key, &salt).expect("saved");
    assert_eq!(locked(&path).expect("a file"), Some(salt));
    let again = load(&path, &stretch("Kilo  Papa", &salt)).expect("the same words");
    assert_eq!(&*again[0].password, SECRET);
    for wrong in [&[][..], &stretch("kilo romeo", &salt)] {
        assert!(load(&path, wrong).is_err());
    }
    let good = fs::read(&path).expect("a file");
    let mut bad = good.clone();
    let n = bad.len() - 9;
    bad[n] ^= 1;
    for bad in [
        bad,
        b"something else entirely".to_vec(),
        vec![],
        b"FFV1".to_vec(),
    ] {
        fs::write(&path, &bad).expect("written");
        let why = load(&path, &key).expect_err("damaged");
        assert!(!format!("{why:?} {why}").contains(SECRET));
        assert_eq!(fs::read(&path).expect("a file"), bad);
    }
    // Another kind of file, and a login with a part that nobody here knows: nothing of it is thrown away
    fs::write(&path, b"FFV2 and more than twenty letters").expect("written");
    let why = load(&path, &[]).expect_err("another kind of file");
    assert_eq!(why.kind(), io::ErrorKind::InvalidData);
    let one = r#"[{"place": "https://example.com", "colour": "red"}]"#;
    assert!(serde_json::from_str::<Vec<Login>>(one).is_err());
}

#[test]
fn a_file_that_is_looked_at_for_a_moment_is_saved_all_the_same() {
    let folder = Folder::new("busy");
    let path = folder.file();
    save(&path, &[login("old")], &[], &OPEN).expect("saved");
    // The virus scanner opens a new file right away
    let looking = open_alone(&path);
    let later = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        drop(looking);
    });
    save(&path, &[login(SECRET)], &[], &OPEN).expect("saved after all");
    later.join().expect("closed");
    assert_eq!(&*load(&path, &[]).expect("opened")[0].password, SECRET);
}

#[test]
fn a_file_that_stays_closed_is_said_and_stays_whole() {
    let folder = Folder::new("closed");
    let path = folder.file();
    save(&path, &[login("old")], &[], &OPEN).expect("saved");
    let before = fs::read(&path).expect("a file");
    let looking = open_alone(&path);
    assert!(save(&path, &[], &[], &OPEN).is_err());
    drop(looking);
    assert_eq!(fs::read(&path).expect("a file"), before);
}

/// Open it so that nobody may take it away.
fn open_alone(path: &std::path::Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    const READ: u32 = 1;
    fs::OpenOptions::new()
        .read(true)
        .share_mode(READ)
        .open(path)
        .expect("open")
}

#[test]
fn codes_of_an_authenticator() {
    // RFC 6238, appendix B
    assert_eq!(
        code("gezd gnbv gy3t qojq gezd gnbv gy3t qojq", 59.0).as_deref(),
        Some("287082")
    );
    assert_eq!(code("not a key!", 59.0), None);
}

#[test]
fn made_passwords() {
    let made: Vec<String> = (0..500)
        .map(|_| make(20, &SETS, dice).to_string())
        .collect();
    let mut other = made.clone();
    other.sort();
    other.dedup();
    assert_eq!(other.len(), 500);
    for text in &made {
        assert_eq!(text.len(), 20);
        assert!(
            !text.contains(['l', 'I', 'O', '0', '1']),
            "looks like something else"
        );
        assert!(SETS.iter().all(|one| text.contains(|c| one.contains(c))));
    }
    assert!(
        make(12, &SETS[..3], dice)
            .chars()
            .all(char::is_alphanumeric)
    );
    // Each number is as likely as the others
    let mut many = [0; 7];
    (0..70_000).for_each(|_| many[dice(7)] += 1);
    assert!(
        many.iter().all(|one| (9_400..10_600).contains(one)),
        "{many:?}"
    );
    assert!(token().len() == 8 && token() != token());
}

#[test]
fn a_text_grows_without_leaving_its_old_place() {
    let mut text = Secret::from("kilo");
    text.push("papa");
    assert_eq!(&*text, "kilopapa");
    assert_eq!(
        format!("{text:?} {:?}", Secret::default()),
        "[kept private] none"
    );
}
