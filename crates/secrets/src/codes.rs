//! The codes of an authenticator (RFC 6238).

use crate::stretch::hmac;
use sha1::Sha1;
use sha2::{Sha256, Sha512};
use xenode_py::re;
use zeroize::Zeroizing;

/// How such a code is mixed. Nearly everybody uses the first one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Sha1,
    Sha256,
    Sha512,
}

/// Base32 as authenticators write it: without the signs at the end. None: these are no such letters.
fn bytes(text: &str) -> Option<Zeroizing<Vec<u8>>> {
    // So many letters over a full group of eight cannot stand for whole bytes
    if !text.is_ascii() || matches!(text.len() % 8, 1 | 3 | 6) {
        return None;
    }
    let mut out = Zeroizing::new(Vec::with_capacity(text.len()));
    let (mut held, mut bits) = (0u32, 0);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'2'..=b'7' => c - b'2' + 26,
            _ => return None,
        };
        held = held << 5 | u32::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// The code that an authenticator app would show at this time. None: that is no secret of one.
pub fn code_of(secret: &str, at: f64, digits: usize, kind: Kind) -> Option<String> {
    let plain = Zeroizing::new(re!(r"[\s=-]").sub("", secret).to_uppercase());
    let (key, when) = (bytes(&plain)?, ((at / 30.0).floor() as u64).to_be_bytes());
    let mac = match kind {
        Kind::Sha1 => hmac::<Sha1>(&key, &[&when]),
        Kind::Sha256 => hmac::<Sha256>(&key, &[&when]),
        Kind::Sha512 => hmac::<Sha512>(&key, &[&when]),
    };
    let start = (mac.last()? & 15) as usize;
    let part: [u8; 4] = mac.get(start..start + 4)?.try_into().ok()?;
    let number = u64::from(u32::from_be_bytes(part) & 0x7fff_ffff) % 10u64.pow(digits as u32);
    Some(format!("{number:0digits$}"))
}

/// The usual kind, with six digits.
pub fn code(secret: &str, at: f64) -> Option<String> {
    code_of(secret, at, 6, Kind::Sha1)
}
