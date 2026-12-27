//! Invented sound that Python can make as well, byte for byte.
#![allow(dead_code)]

use serde_json::Value;

fn number(value: &Value) -> i64 {
    value.as_i64().expect("a number")
}

fn chance(x: i64) -> i64 {
    (x * 1_103_515_245 + 12345) & 0x7fff_ffff
}

/// `[bytes, how loud, seed]`: a hiss. See migration/groups/sound.py.
pub fn noise(some: &Value) -> Vec<u8> {
    let (size, level, mut x) = (
        number(&some[0]) as usize,
        number(&some[1]),
        number(&some[2]),
    );
    let mut out = Vec::with_capacity(size + 1);
    for _ in 0..size / 2 {
        x = chance(x);
        let v = (x >> 12) % (2 * level + 1) - level;
        out.extend((v as i16).to_le_bytes());
    }
    out.resize(size, 0);
    out
}

/// The three hollows of a mouth, for three vowels.
const MOUTHS: [[(f64, f64); 3]; 3] = [
    [(1.87, 0.94), (1.62, 0.93), (0.35, 0.9)],
    [(1.93, 0.96), (0.98, 0.92), (-0.1, 0.9)],
    [(1.9, 0.95), (1.75, 0.93), (0.55, 0.88)],
];

/// `[bytes, how loud, seed]`: something like a voice. See migration/voices.py.
pub fn vowel(some: &Value) -> Vec<u8> {
    let (size, level, mut x) = (
        number(&some[0]) as usize,
        number(&some[1]) as f64,
        number(&some[2]),
    );
    let (every, mut at) = (73 + x % 60, 0);
    let mut out = Vec::with_capacity(size + 1);
    let mut last = [[0.0_f64; 2]; 3];
    for n in 0..size / 2 {
        x = chance(x);
        at += 1;
        let mut beat = ((x >> 12) % 200 - 100) as f64 / 4000.0;
        if at >= every + (n / 1600 % 3) as i64 {
            (at, beat) = (0, 1.0);
        }
        let mut total = 0.0;
        for ((one, two), past) in MOUTHS[n / 4000 % 3].iter().zip(&mut last) {
            let now = beat + one * past[0] - two * past[1];
            *past = [now, past[0]];
            total += now;
        }
        let value = (total * level / 8.0) as i64;
        out.extend((value.clamp(-32768, 32767) as i16).to_le_bytes());
    }
    out.resize(size, 0);
    out
}
