//! From words to a key: scrypt (RFC 7914). It takes a third of a second and 128 MB on purpose, so that nobody can try millions of phrases.

use sha2::Sha256;
use sha2::digest::{Digest, core_api::BlockSizeUser};
use xenode_py::Str;
use zeroize::{Zeroize, Zeroizing};

/// So many blocks have to be kept at the same time, and each of them is so many times 128 bytes long.
const MANY: usize = 1 << 17;
const LONG: usize = 8;
/// Words of 32 bits in a block.
const WORDS: usize = 32 * LONG;

/// HMAC (RFC 2104).
pub fn hmac<D: Digest + BlockSizeUser>(key: &[u8], parts: &[&[u8]]) -> Zeroizing<Vec<u8>> {
    let size = D::block_size();
    let mut pad = Zeroizing::new(vec![0u8; size]);
    if key.len() > size {
        let short = D::digest(key);
        pad[..short.len()].copy_from_slice(&short);
    } else {
        pad[..key.len()].copy_from_slice(key);
    }
    let mut inner = D::new();
    pad.iter_mut().for_each(|one| *one ^= 0x36);
    inner.update(&*pad);
    for part in parts {
        inner.update(part);
    }
    let mut outer = D::new();
    pad.iter_mut().for_each(|one| *one ^= 0x36 ^ 0x5c);
    outer.update(&*pad);
    outer.update(inner.finalize());
    Zeroizing::new(outer.finalize().to_vec())
}

/// PBKDF2 with SHA-256 and one round.
fn spread(key: &[u8], salt: &[u8], many: usize) -> Zeroizing<Vec<u8>> {
    let mut out = Zeroizing::new(Vec::with_capacity(many.next_multiple_of(32)));
    for n in 1..=many.div_ceil(32) as u32 {
        out.extend_from_slice(&hmac::<Sha256>(key, &[salt, &n.to_be_bytes()]));
    }
    out.truncate(many);
    out
}

/// Salsa20 with eight rounds.
fn salsa(b: &mut [u32; 16]) {
    let mut x = *b;
    macro_rules! turn {
        ($a:expr, $b:expr, $c:expr, $by:expr) => {
            x[$a] ^= x[$b].wrapping_add(x[$c]).rotate_left($by)
        };
    }
    for _ in 0..4 {
        for [a, b, c, d] in [[0, 4, 8, 12], [5, 9, 13, 1], [10, 14, 2, 6], [15, 3, 7, 11]] {
            turn!(b, a, d, 7);
            turn!(c, b, a, 9);
            turn!(d, c, b, 13);
            turn!(a, d, c, 18);
        }
        for [a, b, c, d] in [[0, 1, 2, 3], [5, 6, 7, 4], [10, 11, 8, 9], [15, 12, 13, 14]] {
            turn!(b, a, d, 7);
            turn!(c, b, a, 9);
            turn!(d, c, b, 13);
            turn!(a, d, c, 18);
        }
    }
    for (b, x) in b.iter_mut().zip(x) {
        *b = b.wrapping_add(x);
    }
}

/// Mixes one block. `y`: room for it.
fn mix(b: &mut [u32], y: &mut [u32]) {
    let mut x = [0u32; 16];
    x.copy_from_slice(&b[WORDS - 16..]);
    for (n, part) in b.as_chunks::<16>().0.iter().enumerate() {
        for (x, part) in x.iter_mut().zip(part) {
            *x ^= part;
        }
        salsa(&mut x);
        // The even ones go to the first half, the odd ones to the second
        let at = 16 * (n / 2 + n % 2 * LONG);
        y[at..at + 16].copy_from_slice(&x);
    }
    b.copy_from_slice(y);
}

fn scrypt(password: &[u8], salt: &[u8]) -> [u8; 32] {
    let first = spread(password, salt, 4 * WORDS);
    let mut b: Vec<u32> = first
        .as_chunks::<4>()
        .0
        .iter()
        .map(|one| u32::from_le_bytes(*one))
        .collect();
    let (mut y, mut kept) = (vec![0u32; WORDS], vec![0u32; WORDS * MANY]);
    for place in kept.as_chunks_mut::<WORDS>().0 {
        place.copy_from_slice(&b);
        mix(&mut b, &mut y);
    }
    for _ in 0..MANY {
        let at = WORDS * (b[WORDS - 16] as usize % MANY);
        for (b, one) in b.iter_mut().zip(&kept[at..at + WORDS]) {
            *b ^= one;
        }
        mix(&mut b, &mut y);
    }
    let mut last = Zeroizing::new(Vec::with_capacity(4 * WORDS));
    b.iter().for_each(|one| last.extend(one.to_le_bytes()));
    for one in [&mut b, &mut y, &mut kept] {
        one.zeroize();
    }
    let mut key = [0; 32];
    key.copy_from_slice(&spread(password, &last, 32));
    key
}

/// The key for a passphrase. Capital letters and the space between the words do not matter.
pub fn stretch(words: &str, salt: &[u8]) -> [u8; 32] {
    let words = Zeroizing::new(words.casefold().squash());
    scrypt(words.as_bytes(), salt)
}
