//! The file with the logins. Windows keeps it sealed for this user, and a passphrase of theirs can lock it as well. It is taken as it is: nobody
//! here looks at a login, except to see that the file is in order, and to put two files together.

use crate::damaged;
use serde_json::Value;
use std::{
    fs,
    io::{self, ErrorKind},
    path::Path,
};
use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};

const FILE: &str = "logins.bin";
const MARK: &[u8] = b"FFV1";
/// Instead of the salt of a passphrase: there is none.
const OPEN: [u8; 16] = [0; 16];
/// How everything begins that Windows has sealed.
const SEAL: [u8; 20] = [
    0x01, 0x00, 0x00, 0x00, 0xd0, 0x8c, 0x9d, 0xdf, 0x01, 0x15, 0xd1, 0x11, 0x8c, 0x7a, 0x00, 0xc0,
    0x4f, 0xc2, 0x97, 0xeb,
];

/// What came of taking them over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// So many are new.
    New(usize),
    /// There are some here already, and one of the two files is locked.
    Locked,
}

enum Logins {
    Open(Vec<Value>),
    /// Only the passphrase opens them.
    Locked,
}

type Turn = unsafe fn(&[u8]) -> windows::core::Result<Vec<u8>>;

/// The bytes that Windows gives back. Its own copy is wiped.
///
/// # Safety
/// `blob` has to come from one of the two calls below.
unsafe fn taken(blob: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    // SAFETY: Windows has put so many bytes there, and they are ours to release.
    unsafe {
        let bytes = std::slice::from_raw_parts_mut(blob.pbData, blob.cbData as usize);
        let out = bytes.to_vec();
        bytes.fill(0);
        _ = LocalFree(Some(HLOCAL(blob.pbData.cast())));
        out
    }
}

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    }
}

/// Never shows a window.
unsafe fn seal(bytes: &[u8]) -> windows::core::Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: Windows only reads `bytes`, and gives a new piece of memory back.
    unsafe {
        CryptProtectData(
            &blob(bytes),
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )?;
        Ok(taken(out))
    }
}

unsafe fn unseal(bytes: &[u8]) -> windows::core::Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: as in `seal`.
    unsafe {
        CryptUnprotectData(
            &blob(bytes),
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )?;
        Ok(taken(out))
    }
}

fn turned(turn: Turn, bytes: &[u8]) -> io::Result<Vec<u8>> {
    // SAFETY: both of them take any bytes.
    unsafe { turn(bytes) }.map_err(|_| damaged())
}

/// Whether this can be a login: a place, and texts for the rest.
fn is_login(one: &Value) -> bool {
    one["place"].is_string()
        && ["name", "user", "password", "totp", "old", "id"]
            .iter()
            .all(|name| one[name].is_null() || one[name].is_string())
}

fn open(bytes: &[u8]) -> io::Result<Logins> {
    let (Some(head), Some(sealed)) = (bytes.get(..20), bytes.get(20..)) else {
        return Err(damaged());
    };
    if &head[..4] != MARK || !sealed.starts_with(&SEAL) {
        return Err(damaged());
    }
    if head[4..] != OPEN {
        return Ok(Logins::Locked);
    }
    let mut plain = turned(unseal, sealed)?;
    let all = serde_json::from_slice(&plain);
    plain.fill(0);
    match all {
        Ok(Value::Array(all)) if all.iter().all(is_login) => Ok(Logins::Open(all)),
        _ => Err(damaged()),
    }
}

fn close(all: &[Value]) -> io::Result<Vec<u8>> {
    let mut plain = serde_json::to_vec(all)?;
    let sealed = turned(seal, &plain);
    plain.fill(0);
    Ok([MARK, &OPEN, &sealed?].concat())
}

fn read(folder: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(folder.join(FILE)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The logins in this folder come to ours. One that is here already for the same place and the same user stays.
pub fn take(folder: &Path) -> io::Result<Came> {
    let Some(bytes) = read(folder)? else {
        return Ok(Came::New(0));
    };
    let old = open(&bytes)?;
    let own = xenode_home::file(FILE);
    let Some(here) = read(&xenode_home::folder())? else {
        let many = match &old {
            Logins::Open(all) => all.len(),
            Logins::Locked => 1, // nobody knows how many
        };
        if many > 0 {
            xenode_home::write(&own, &bytes)?;
        }
        return Ok(Came::New(many));
    };
    if here == bytes {
        return Ok(Came::New(0));
    }
    let (Logins::Open(old), Logins::Open(mut here)) = (old, open(&here)?) else {
        return Ok(Came::Locked);
    };
    let same = |a: &Value, b: &Value| {
        a["id"].is_string() && a["id"] == b["id"]
            || a["place"] == b["place"] && a["user"] == b["user"]
    };
    let fresh: Vec<Value> = old
        .into_iter()
        .filter(|one| !here.iter().any(|mine| same(mine, one)))
        .collect();
    let many = fresh.len();
    if many > 0 {
        here.extend(fresh);
        xenode_home::write(&own, &close(&here)?)?;
    }
    Ok(Came::New(many))
}

/// For tests: a file as the old app writes it.
pub fn made(all: &[Value]) -> io::Result<Vec<u8>> {
    close(all)
}

/// For tests: what is in such a file. None: it is locked.
pub fn looked(bytes: &[u8]) -> io::Result<Option<Vec<Value>>> {
    Ok(match open(bytes)? {
        Logins::Open(all) => Some(all),
        Logins::Locked => None,
    })
}
