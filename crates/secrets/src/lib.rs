//! Logins that Windows keeps sealed for this user.
//!
//! A secret goes from the file into the one right field and nowhere else: no keyboard, no clipboard, no model, no log. The task process reads the
//! file to fill something in, the desk to keep something.
#![cfg(windows)]

mod codes;
mod made;
mod place;
mod seal;
mod stretch;

pub use codes::{Kind, code, code_of};
pub use made::{SETS, dice, export, make, token};
pub use place::{domain, origin};
pub use stretch::stretch;
pub use zeroize::Zeroizing;

use serde::{Deserialize, Deserializer};
use std::{
    fmt,
    fs::{self, File},
    io::{self, Write},
    ops::Deref,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};
use xenode_py::json::quoted;
use zeroize::Zeroize;

/// A text that nobody may read. It shows nothing when it is printed, and its place in memory is wiped as soon as nobody needs it.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// Put these characters behind it.
    pub fn push(&mut self, more: &str) {
        // A text that grows leaves its old place behind: so it gets a new one, and the old one is wiped
        let mut whole = String::with_capacity(self.0.len() + more.len());
        whole += &self.0;
        whole += more;
        self.0.zeroize();
        self.0 = whole;
    }
}

impl From<String> for Secret {
    fn from(text: String) -> Secret {
        Secret(text)
    }
}

impl From<&str> for Secret {
    fn from(text: &str) -> Secret {
        Secret(text.to_owned())
    }
}

impl Deref for Secret {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(if self.0.is_empty() {
            "none"
        } else {
            "[kept private]"
        })
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl<'a> Deserialize<'a> for Secret {
    fn deserialize<D: Deserializer<'a>>(from: D) -> Result<Secret, D::Error> {
        String::deserialize(from).map(Secret)
    }
}

/// One login. The names of its parts are those in the file.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    /// “https://example.com” or the full path of a program.
    pub place: String,
    /// What the person calls it, when there are several for one place.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub user: Secret,
    #[serde(default)]
    pub password: Secret,
    /// The secret of an authenticator, in the letters of base32.
    #[serde(default)]
    pub totp: Secret,
    /// The password before a change that nobody has confirmed yet.
    #[serde(default)]
    pub old: Secret,
    /// Further origins of the same service, each added by the person on that page.
    #[serde(default)]
    pub also: Vec<String>,
    /// When the password was changed last, in seconds since 1970. 0: never.
    #[serde(default)]
    pub changed: f64,
    /// By this the task process gets to know which one is meant, and not what is in it.
    #[serde(default = "token")]
    pub id: String,
}

impl Login {
    pub fn new(place: &str, user: &str, id: String) -> Login {
        Login {
            place: place.to_owned(),
            user: user.into(),
            id,
            ..Login::default()
        }
    }

    /// Whether it was saved for this place, or the person has added that.
    pub fn is_for(&self, place: &str) -> bool {
        !place.is_empty() && (self.place == place || self.also.iter().any(|one| one == place))
    }
}

/// Those that were saved for this place.
pub fn find<'a>(logins: &'a [Login], place: &str) -> Vec<&'a Login> {
    logins.iter().filter(|one| one.is_for(place)).collect()
}

// ---- the file

const MARK: &[u8; 4] = b"FFV1";
/// Stands in the file where the salt would be, when there is no passphrase.
pub const OPEN: [u8; 16] = [0; 16];
/// The mark and the salt.
const HEAD: usize = 20;

/// Where the logins lie. Never beside the program: that is public.
pub fn file() -> PathBuf {
    xenode_home::file("logins.bin")
}

fn strange() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "not a login file")
}

/// The salt when a passphrase is needed.
pub fn locked(path: &Path) -> io::Result<Option<[u8; 16]>> {
    if !path.exists() {
        return Ok(None);
    }
    salt(&fs::read(path)?)
}

fn salt(all: &[u8]) -> io::Result<Option<[u8; 16]>> {
    let (mark, rest) = all.split_first_chunk::<4>().ok_or_else(strange)?;
    let (salt, _) = rest.split_first_chunk::<16>().ok_or_else(strange)?;
    if mark != MARK {
        return Err(strange());
    }
    Ok((*salt != OPEN).then_some(*salt))
}

/// Everything that is kept. An error: the wrong passphrase, or a damaged file. `key`: what comes of the passphrase, else nothing.
pub fn load(path: &Path, key: &[u8]) -> io::Result<Vec<Login>> {
    if !path.exists() {
        return Ok(vec![]);
    }
    let all = fs::read(path)?;
    salt(&all)?;
    let plain = seal::open(&all[HEAD..], key)?;
    serde_json::from_slice(&plain).map_err(|_| strange()) // what was wrong could name a part of it
}

/// The old file stays whole until the new one is on the disk.
pub fn save(path: &Path, logins: &[Login], key: &[u8], salt: &[u8; 16]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let sealed = seal::seal(written(logins).as_bytes(), key)?;
    let fresh = path.with_extension("new");
    let mut file = File::create(&fresh)?;
    for part in [&MARK[..], salt, &sealed] {
        file.write_all(part)?;
    }
    file.sync_all()?;
    drop(file);
    let mut tries = 20;
    loop {
        match fs::rename(&fresh, path) {
            // The virus scanner looks at it for a moment
            Err(why) if tries > 0 && busy(&why) => tries -= 1,
            done => return done,
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Somebody else has it open.
fn busy(why: &io::Error) -> bool {
    why.kind() == io::ErrorKind::PermissionDenied || matches!(why.raw_os_error(), Some(5 | 32 | 33))
}

/// To the letter what Python writes, so that either app can read it.
pub fn written(logins: &[Login]) -> Zeroizing<String> {
    let most = |text: &str| 12 * text.len() + 16;
    let size = |one: &Login| {
        let texts: [&str; 7] = [
            &one.place,
            &one.name,
            &one.user,
            &one.password,
            &one.totp,
            &one.old,
            &one.id,
        ];
        let also: usize = one.also.iter().map(|text| most(text)).sum();
        200 + also + texts.into_iter().map(most).sum::<usize>()
    };
    // As large as it can get, for one that grows leaves pieces behind
    let mut out = Zeroizing::new(String::with_capacity(
        2 + logins.iter().map(size).sum::<usize>(),
    ));
    out.push('[');
    for (n, one) in logins.iter().enumerate() {
        *out += if n > 0 { ", {" } else { "{" };
        for (name, text) in [
            ("place", &*one.place),
            ("name", &one.name),
            ("user", &one.user),
            ("password", &one.password),
            ("totp", &one.totp),
            ("old", &one.old),
        ] {
            *out += "\"";
            *out += name;
            *out += "\": ";
            quoted(text, true, &mut out);
            *out += ", ";
        }
        *out += "\"also\": [";
        for (n, place) in one.also.iter().enumerate() {
            *out += if n > 0 { ", " } else { "" };
            quoted(place, true, &mut out);
        }
        *out += "], \"changed\": ";
        if one.changed == 0.0 {
            out.push('0');
        } else {
            *out += &xenode_py::number::repr(one.changed);
        }
        *out += ", \"id\": ";
        quoted(&one.id, true, &mut out);
        out.push('}');
    }
    out.push(']');
    out
}

/// What a window in front wants, for the conversation. No value is told.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Where it belongs: “https://example.com”, or the path of a program. "" when no secret may go there.
    pub place: String,
    /// Then this is what to tell the person.
    pub why: String,
    /// How many fields there are for a password.
    pub passwords: usize,
    /// There is one field for a user name.
    pub user: bool,
    /// There is a field for a code, or a box for each of its digits.
    pub code: bool,
    /// How many digits it takes. 0: nothing tells that.
    pub digits: usize,
    /// The browser has filled in the password already.
    pub filled: bool,
    /// How the buttons after the fields are called that could send the form.
    pub buttons: Vec<String>,
}
