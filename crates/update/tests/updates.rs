//! New versions from a server that only exists for these tests, on this PC. The keys are made here, and thrown away afterwards.

use base64::{Engine, engine::general_purpose::STANDARD};
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
};
use xenode_update::{MARK, Newest, No, Source, Version, install};

const PRODUCT: &str = "com.example.app";

/// What lies at a path: the status, more lines for the head, and the content. The number: so many bytes are said to come.
#[derive(Clone)]
struct Thing {
    status: u16,
    more: String,
    body: Vec<u8>,
    says: usize,
}

impl Thing {
    fn new(body: impl Into<Vec<u8>>) -> Thing {
        let body = body.into();
        Thing {
            status: 200,
            more: String::new(),
            says: body.len(),
            body,
        }
    }

    fn moved(to: &str) -> Thing {
        Thing {
            status: 302,
            more: format!("Location: {to}\r\n"),
            ..Thing::new("")
        }
    }
}

struct Server {
    base: String,
    things: Arc<Mutex<HashMap<String, Thing>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn new() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a place");
        let base = format!("http://{}", listener.local_addr().expect("an address"));
        let things: Arc<Mutex<HashMap<String, Thing>>> = Arc::default();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let (all, heard) = (things.clone(), asked.clone());
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let (mut path, mut head) = (String::new(), String::new());
                for line in BufReader::new(stream.try_clone().expect("a handle")).lines() {
                    let Ok(line) = line else { break };
                    if path.is_empty() {
                        path = line.split(' ').nth(1).unwrap_or("").to_owned();
                    }
                    if line.is_empty() {
                        break;
                    }
                    head += &format!("{line}\n");
                }
                heard.lock().expect("fine").push(head);
                let thing = all.lock().expect("fine").get(&path).cloned();
                let thing = thing.unwrap_or(Thing {
                    status: 404,
                    ..Thing::new("<html>nothing</html>")
                });
                let head = format!(
                    "HTTP/1.1 {} X\r\nContent-Length: {}\r\n{}\r\n",
                    thing.status, thing.says, thing.more
                );
                _ = stream.write_all(head.as_bytes());
                _ = stream.write_all(&thing.body);
            }
        });
        Server {
            base,
            things,
            asked,
        }
    }

    fn put(&self, path: &str, thing: Thing) {
        self.things.lock().expect("fine").insert(path.into(), thing);
    }
}

/// Somebody who makes versions, and the app that waits for them.
struct Maker {
    server: Server,
    key: Ed25519KeyPair,
    folder: PathBuf,
    setup: Vec<u8>,
}

fn pair() -> Ed25519KeyPair {
    let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("a key");
    Ed25519KeyPair::from_pkcs8(made.as_ref()).expect("a key")
}

fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

impl Maker {
    fn new(name: &str) -> Maker {
        let folder = std::env::temp_dir().join(format!("xenode-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        Maker {
            server: Server::new(),
            key: pair(),
            folder,
            setup: (0..300_000u32).map(|n| (n * 7 % 251) as u8).collect(),
        }
    }

    fn source(&self) -> Source {
        Source {
            address: format!("{}/app/new.json", self.server.base),
            key: self.key.public_key().as_ref().to_vec(),
            product: PRODUCT.into(),
            own: Version::of("0.1.0").expect("a version"),
        }
    }

    fn about(&self) -> Value {
        json!({
            "product": PRODUCT, "version": "0.2.0", "file": "setup 0.2.0.exe", "size": self.setup.len(), "sha256": hash(&self.setup),
            "news": "It hears you better.",
        })
    }

    fn sign(&self, text: &[u8]) -> String {
        STANDARD.encode(self.key.sign(&[MARK, text].concat()))
    }

    /// Put a description there, with its signature, and the installer.
    fn publish(&self, about: &Value) {
        let text = about.to_string();
        let sign = self.sign(text.as_bytes());
        self.server.put("/app/new.json", Thing::new(text));
        self.server
            .put("/app/new.json.sig", Thing::new(sign + "\n"));
        self.server
            .put("/app/setup%200.2.0.exe", Thing::new(self.setup.clone()));
    }

    fn look(&self, about: &Value) -> Result<Option<Newest>, No> {
        self.publish(about);
        self.source().look()
    }
}

impl Drop for Maker {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.folder);
    }
}

fn with(mut about: Value, name: &str, value: Value) -> Value {
    about[name] = value;
    about
}

#[test]
fn a_new_version_is_found_and_brought() {
    let maker = Maker::new("found");
    let newest = maker.look(&maker.about()).expect("signed").expect("newer");
    assert_eq!(
        (newest.version.as_str(), newest.news.as_str()),
        ("0.2.0", "It hears you better.")
    );
    let file = maker
        .source()
        .bring(&newest, &maker.folder)
        .expect("brought");
    assert_eq!(fs::read(&file).expect("a file"), maker.setup);
    assert_eq!(file.file_name().expect("a name"), "setup-0.2.0.exe");
    // What it says about itself is the name of the product and its version, and nothing about the user
    for head in maker.server.asked.lock().expect("fine").iter() {
        let lines: Vec<&str> = head.lines().skip(1).collect();
        let names: Vec<&str> = lines
            .iter()
            .filter_map(|line| Some(line.split_once(':')?.0))
            .collect();
        assert_eq!(
            names,
            [
                "Host",
                "Accept-Encoding",
                "Accept",
                "User-Agent",
                "Connection"
            ],
            "{head}"
        );
    }
    // The next one takes the place of the last
    fs::write(maker.folder.join("setup-0.1.5.exe"), "old").expect("written");
    fs::write(maker.folder.join("setup-0.1.6.part"), "half").expect("written");
    fs::write(maker.folder.join("something of the user.txt"), "kept").expect("written");
    maker
        .source()
        .bring(&newest, &maker.folder)
        .expect("brought");
    let mut all: Vec<String> = fs::read_dir(&maker.folder)
        .expect("a folder")
        .map(|one| {
            one.expect("a file")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    all.sort();
    assert_eq!(all, ["setup-0.2.0.exe", "something of the user.txt"]);
}

#[test]
fn nothing_newer() {
    let maker = Maker::new("same");
    for version in ["0.1.0", "0.0.9"] {
        assert_eq!(
            maker.look(&with(maker.about(), "version", json!(version))),
            Ok(None),
            "{version}"
        );
    }
}

#[test]
fn only_the_right_signature_counts() {
    let maker = Maker::new("signed");
    let source = maker.source();
    let text = maker.about().to_string();
    let good = maker.sign(text.as_bytes());
    assert!(
        source
            .judge(text.as_bytes(), good.as_bytes())
            .expect("signed")
            .is_some()
    );
    // One letter of the text is another one
    let other = text.replace("0.2.0", "0.3.0");
    assert_eq!(
        source.judge(other.as_bytes(), good.as_bytes()),
        Err(No::Unsigned)
    );
    assert_eq!(
        source.judge(format!("{text} ").as_bytes(), good.as_bytes()),
        Err(No::Unsigned)
    );
    // Somebody else has signed it
    let stranger = STANDARD.encode(pair().sign(&[MARK, text.as_bytes()].concat()));
    assert_eq!(
        source.judge(text.as_bytes(), stranger.as_bytes()),
        Err(No::Unsigned)
    );
    // The right key has signed it, but for something else
    let bare = STANDARD.encode(maker.key.sign(text.as_bytes()));
    assert_eq!(
        source.judge(text.as_bytes(), bare.as_bytes()),
        Err(No::Unsigned)
    );
    for nonsense in ["", "AAAA", "not base64!", "<html>"] {
        assert_eq!(
            source.judge(text.as_bytes(), nonsense.as_bytes()),
            Err(No::Unsigned),
            "{nonsense}"
        );
    }
    // No signature lies there at all
    maker.server.put("/app/new.json", Thing::new(text));
    assert_eq!(source.look(), Err(No::Unsigned));
}

#[test]
fn a_signed_description_has_to_make_sense() {
    let maker = Maker::new("sense");
    for (name, value) in [
        ("product", json!("com.example.other")),
        ("product", Value::Null),
        ("version", json!("newest")),
        ("version", json!(2)),
        ("size", json!(0)),
        ("size", json!(-5)),
        ("size", json!(9_000_000_000_000u64)),
        ("sha256", json!("abc")),
        ("sha256", json!("Z".repeat(64))),
        ("sha256", json!(hash(b"x").to_uppercase())),
        ("file", json!("http://example.com/setup.exe")),
        ("file", json!("file:///c:/windows/notepad.exe")),
        ("file", json!("//example.com/setup.exe")),
    ] {
        let about = with(maker.about(), name, value.clone());
        assert_eq!(maker.look(&about), Err(No::Unsigned), "{name} {value}");
    }
    maker
        .server
        .put("/app/new.json", Thing::new("x".repeat(20_000)));
    assert_eq!(
        maker.source().look(),
        Err(No::Unsigned),
        "nobody writes so much"
    );
}

#[test]
fn the_way_there() {
    let maker = Maker::new("way");
    maker.publish(&maker.about());
    let asks = |address: String| {
        Source {
            address,
            ..maker.source()
        }
        .look()
    };
    // It lies somewhere else by now
    maker
        .server
        .put("/latest/new.json", Thing::moved("/app/new.json"));
    maker.server.put(
        "/latest/new.json.sig",
        Thing::moved(&format!("{}/app/new.json.sig", maker.server.base)),
    );
    assert!(
        asks(format!("{}/latest/new.json", maker.server.base))
            .expect("signed")
            .is_some()
    );
    // Nobody may lead it to a place without encryption, or round and round
    maker
        .server
        .put("/bad/new.json", Thing::moved("http://example.com/new.json"));
    maker
        .server
        .put("/round/new.json", Thing::moved("/round/new.json"));
    maker.server.put(
        "/empty/new.json",
        Thing {
            more: String::new(),
            ..Thing::moved("")
        },
    );
    for path in ["bad", "round", "empty", "nothing"] {
        assert_eq!(
            asks(format!("{}/{path}/new.json", maker.server.base)),
            Err(No::Away),
            "{path}"
        );
    }
    // Nobody is there
    let gone = TcpListener::bind("127.0.0.1:0")
        .expect("a place")
        .local_addr()
        .expect("an address");
    assert_eq!(asks(format!("http://{gone}/new.json")), Err(No::Away));
    assert_eq!(
        asks("http://example.com/new.json".into()),
        Err(No::Away),
        "never without encryption"
    );
}

#[test]
fn only_the_announced_file_is_kept() {
    let maker = Maker::new("file");
    let newest = maker.look(&maker.about()).expect("signed").expect("newer");
    let bring = || maker.source().bring(&newest, &maker.folder);
    let path = "/app/setup%200.2.0.exe";
    let nothing = || fs::read_dir(&maker.folder).map_or(0, |all| all.count());
    // One byte is another one
    let mut other = maker.setup.clone();
    other[1000] ^= 1;
    maker.server.put(path, Thing::new(other));
    assert_eq!((bring(), nothing()), (Err(No::Other), 0));
    // Too much, too little, and a line that breaks off
    maker
        .server
        .put(path, Thing::new([maker.setup.as_slice(), b"more"].concat()));
    assert_eq!((bring(), nothing()), (Err(No::Other), 0));
    maker.server.put(path, Thing::new(&maker.setup[..1000]));
    assert_eq!((bring(), nothing()), (Err(No::Other), 0));
    let cut = Thing {
        body: maker.setup[..1000].to_vec(),
        ..Thing::new(maker.setup.clone())
    };
    maker.server.put(path, cut);
    assert_eq!((bring(), nothing()), (Err(No::Away), 0));
    // There is no place for it
    maker.server.put(path, Thing::new(maker.setup.clone()));
    let taken = maker.folder.join("taken");
    fs::write(&taken, "a file, and no folder").expect("written");
    assert_eq!(maker.source().bring(&newest, &taken), Err(No::Full));
    assert!(bring().is_ok());
}

#[cfg(windows)]
#[test]
fn it_is_looked_at_again_before_it_is_started() {
    let maker = Maker::new("start");
    fs::create_dir_all(&maker.folder).expect("a folder");
    // A small program of Windows that does nothing with what it is told
    let file = maker.folder.join("setup-0.2.0.exe");
    fs::copy(r"C:\Windows\System32\hostname.exe", &file).expect("copied");
    let data = fs::read(&file).expect("read");
    let about = with(
        with(maker.about(), "sha256", json!(hash(&data))),
        "size",
        json!(data.len()),
    );
    let newest: Newest = serde_json::from_value(about).expect("a description");
    assert_eq!(install(&file, &newest, &maker.folder, &[]), Ok(()));
    // Somebody has changed it since it was brought
    fs::write(&file, [data.as_slice(), b"x"].concat())
        .or_else(|_| {
            thread::sleep(std::time::Duration::from_millis(500)); // it may still run
            fs::write(&file, [data.as_slice(), b"x"].concat())
        })
        .expect("changed");
    assert_eq!(install(&file, &newest, &maker.folder, &[]), Err(No::Other));
    fs::remove_file(&file).expect("removed");
    assert_eq!(install(&file, &newest, &maker.folder, &[]), Err(No::Other));
}
