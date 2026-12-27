//! New passwords, and the logins as a file for another program.

use crate::Login;
use xenode_py::{Str, re};
use zeroize::Zeroizing;

/// Nothing in these looks like something else.
pub const SETS: [&str; 4] = [
    "abcdefghijkmnpqrstuvwxyz",
    "ABCDEFGHJKLMNPQRSTUVWXYZ",
    "23456789",
    "-_.!",
];

/// A number below `n` that nobody can guess.
pub fn dice(n: usize) -> usize {
    let n = n.max(1) as u64;
    let fair = u64::MAX - u64::MAX % n; // what lies above it would make some numbers more likely
    loop {
        // Without chance from Windows there is no password at all: better to stop than to make one that can be guessed
        let one = getrandom::u64().expect("Windows gives no random numbers");
        if one < fair {
            return (one % n) as usize;
        }
    }
}

/// The number of a login in the file: eight letters of 0 to f.
pub fn token() -> String {
    (0..8)
        .filter_map(|_| char::from_digit(dice(16) as u32, 16))
        .collect()
}

/// A new password with something out of each of the sets. `dice`: gives a number below another one.
pub fn make(
    length: usize,
    sets: &[&str],
    mut dice: impl FnMut(usize) -> usize,
) -> Zeroizing<String> {
    let all: Vec<char> = sets.concat().chars().collect();
    loop {
        let mut text = Zeroizing::new(String::with_capacity(4 * length));
        for _ in 0..length {
            text.push(all[dice(all.len())]);
        }
        if sets.iter().all(|one| text.contains(|c| one.contains(c))) {
            return text;
        }
    }
}

/// As Chromium writes it, so that Edge and Chrome can read it back.
pub fn export(logins: &[Login]) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::from("name,url,username,password,note\r\n"));
    for one in logins {
        let name = one.place.rpartition("//").2;
        for part in [name, &one.place, &one.user, &one.password, ""] {
            if re!("[,\"\r\n]").has(part) {
                out.push('"');
                *out += &part.replace('"', "\"\"");
                out.push('"');
            } else {
                *out += part;
            }
            out.push(',');
        }
        out.pop();
        *out += "\r\n";
    }
    out
}
