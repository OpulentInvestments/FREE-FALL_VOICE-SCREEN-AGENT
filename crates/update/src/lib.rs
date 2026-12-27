//! New versions of the app.
//!
//! What is newest stands in a small file at an address that comes from outside: `XENODE_UPDATES` in freefall.env. Without an address, or
//! without a public key in this build, there are no updates, and nobody is ever asked anything.
//!
//! That file is signed. So whoever holds the server, or stands on the way there, can neither invent a version nor offer an old one as new: the
//! number, the size and the hash of the installer are all in it. The installer is only started when it is the very file that was announced. It
//! is looked at again at the last moment, while nobody can change it.

use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
};
use xenode_cloud::fetch::{beside, fetch, safe};

/// Is written before the description when it is signed. So nothing else that this key has ever signed can be taken for one.
pub const MARK: &[u8] = b"a new version of the app\n";
/// A description is never longer than this, and an installer neither.
const SHORT: u64 = 16 * 1024;
const LONG: u64 = 4 * 1024 * 1024 * 1024;

/// The number of a version, as 0.2.10. Nothing else is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    pub fn of(text: &str) -> Option<Version> {
        let mut all = [0; 3];
        let mut parts = text.split('.');
        for one in &mut all {
            let part = parts.next()?;
            let plain = part.bytes().all(|c| c.is_ascii_digit());
            let fine = plain && (part.len() == 1 || !part.starts_with('0'));
            *one = part.parse().ok().filter(|_| fine)?;
        }
        parts.next().is_none().then_some(Version(all))
    }

    /// The version of this build.
    pub fn own() -> Option<Version> {
        Version::of(env!("CARGO_PKG_VERSION"))
    }
}

/// What is said about a version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Newest {
    /// The mark of the product: the same key may sign others.
    pub product: String,
    pub version: String,
    /// Where the installer lies. A name alone lies beside the description.
    pub file: String,
    pub size: u64,
    /// The hash of it, SHA-256 in small letters.
    pub sha256: String,
    /// One or two sentences for the user.
    #[serde(default)]
    pub news: String,
}

/// Why nothing came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// Nobody answers there, or there is no such file.
    Away,
    /// It was not signed with the right key, or says something that no maker would write.
    Unsigned,
    /// The installer is not the one that was announced.
    Other,
    /// It cannot be kept on this PC.
    Full,
}

impl No {
    /// What the user hears.
    pub fn told(self) -> &'static str {
        match self {
            No::Away => {
                "I can't reach the place where new versions of Freefall lie. Please try again later."
            }
            No::Unsigned => {
                "What lies there was not signed by the maker of Freefall. I left it alone."
            }
            No::Other => "The file that came is not the one that was announced. I threw it away.",
            No::Full => "I could not keep the new version on this PC.",
        }
    }
}

/// Where new versions come from, and whose signature counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub address: String,
    pub key: Vec<u8>,
    pub product: String,
    pub own: Version,
}

impl Source {
    /// What was set for this app. None: there are no updates, or this one was not installed but only built.
    pub fn known() -> Option<Source> {
        let address = xenode_home::setting("XENODE_UPDATES");
        let key = STANDARD.decode(env!("UPDATE_KEY")).ok()?;
        let installed = xenode_home::beside().join("uninstall.exe").is_file();
        (installed && key.len() == 32 && safe(&address)).then_some(Source {
            address,
            key,
            product: env!("UPDATE_PRODUCT").to_owned(),
            own: Version::own()?,
        })
    }

    /// Look what is newest. None: there is nothing newer than this app.
    pub fn look(&self) -> Result<Option<Newest>, No> {
        let read = |address: &str| {
            let mut all = Vec::new();
            fetch(address, SHORT, &mut |piece| {
                all.extend_from_slice(piece);
                Ok(())
            })
            .map_err(|error| match error.kind() {
                ErrorKind::FileTooLarge => No::Unsigned,
                _ => No::Away,
            })?;
            Ok(all)
        };
        let text = read(&self.address)?;
        let signature = read(&signature_of(&self.address)).map_err(|no| match no {
            // The description is there, so somebody would have to be there as well
            No::Away => No::Unsigned,
            no => no,
        })?;
        self.judge(&text, &signature)
    }

    /// The same for what has come: its text, and the signature in the letters of Base64.
    pub fn judge(&self, text: &[u8], signature: &[u8]) -> Result<Option<Newest>, No> {
        let signature = STANDARD
            .decode(signature.trim_ascii())
            .map_err(|_| No::Unsigned)?;
        UnparsedPublicKey::new(&ED25519, &self.key)
            .verify(&[MARK, text].concat(), &signature)
            .map_err(|_| No::Unsigned)?;
        let newest: Newest = serde_json::from_slice(text).map_err(|_| No::Unsigned)?;
        let version = Version::of(&newest.version).ok_or(No::Unsigned)?;
        let hash = newest.sha256.len() == 64
            && newest
                .sha256
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c));
        let fine = newest.product == self.product
            && hash
            && (1..=LONG).contains(&newest.size)
            && beside(&self.address, &newest.file).is_some_and(|file| safe(&file));
        if !fine {
            return Err(No::Unsigned);
        }
        Ok((version > self.own).then_some(newest))
    }

    /// Bring the installer of that version into this folder. Gives the file, which is the one that was announced.
    pub fn bring(&self, newest: &Newest, folder: &Path) -> Result<PathBuf, No> {
        let address = beside(&self.address, &newest.file).ok_or(No::Unsigned)?;
        clear(folder);
        fs::create_dir_all(folder).map_err(|_| No::Full)?;
        let file = folder.join(format!("setup-{}.exe", newest.version));
        let part = file.with_extension("part");
        let mut out = File::create(&part).map_err(|_| No::Full)?;
        let (mut hash, mut size, mut full) = (Sha256::new(), 0, false);
        let came = fetch(&address, newest.size, &mut |piece| {
            hash.update(piece);
            size += piece.len() as u64;
            out.write_all(piece).inspect_err(|_| full = true)
        });
        let kept = out.sync_all().is_ok();
        drop(out);
        let done = match came {
            _ if full || !kept => Err(No::Full),
            Ok(()) if size == newest.size && letters(hash) == newest.sha256 => {
                fs::rename(&part, &file).map_err(|_| No::Full)
            }
            Ok(()) => Err(No::Other),
            Err(error) if error.kind() == ErrorKind::FileTooLarge => Err(No::Other),
            Err(_) => Err(No::Away),
        };
        done.inspect_err(|_| _ = fs::remove_file(&part))?;
        Ok(file)
    }
}

/// The signature lies beside the description: “new.json.sig”.
fn signature_of(address: &str) -> String {
    match address.split_once('?') {
        Some((file, query)) => format!("{file}.sig?{query}"),
        None => format!("{address}.sig"),
    }
}

/// Throw away what an older update has left in its folder.
pub fn clear(folder: &Path) {
    for one in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = one.file_name().to_string_lossy().into_owned();
        if name.starts_with("setup-") && (name.ends_with(".exe") || name.ends_with(".part")) {
            _ = fs::remove_file(one.path());
        }
    }
}

fn letters(hash: Sha256) -> String {
    format!("{:x}", hash.finalize())
}

/// Hold a file so that nobody can change it, and see that it is still the one that was announced.
fn hold(file: &Path, newest: &Newest) -> Result<File, No> {
    let mut how = fs::OpenOptions::new();
    how.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        how.share_mode(1); // others may read it, and nothing else
    }
    let mut held = how.open(file).map_err(|_| No::Other)?;
    let (mut hash, mut size, mut piece) = (Sha256::new(), 0, vec![0; 1 << 16]);
    loop {
        match held.read(&mut piece) {
            Ok(0) => break,
            Ok(many) => {
                hash.update(&piece[..many]);
                size += many as u64;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Err(No::Other),
        }
    }
    if size == newest.size && letters(hash) == newest.sha256 {
        Ok(held)
    } else {
        Err(No::Other)
    }
}

/// Start the installer. It closes the app, puts the new one into the same folder and starts it. `more`: what else it is told.
#[cfg(windows)]
pub fn install(file: &Path, newest: &Newest, into: &Path, more: &[&str]) -> Result<(), No> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    let held = hold(file, newest)?;
    let started = Command::new(file)
        .args(["/S", "/AGAIN"])
        .args(more)
        .raw_arg(format!("/D={}", into.display())) // NSIS wants it as the last one, and without quotation marks
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    drop(held);
    started.map(drop).map_err(|_: io::Error| No::Other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_have_an_order() {
        let of = |text| Version::of(text);
        assert!(of("0.2.0") > of("0.1.9"));
        assert!(of("0.10.0") > of("0.9.0"));
        assert!(of("1.0.0") > of("0.99.99"));
        assert_eq!(of("0.1.0"), Some(Version([0, 1, 0])));
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "v1.2.3",
            "1.2.3-beta",
            "01.2.3",
            "1. 2.3",
            "+1.2.3",
            "1.2.99999999999",
        ] {
            assert_eq!(of(bad), None, "{bad}");
        }
        assert!(Version::own().is_some());
    }
}
