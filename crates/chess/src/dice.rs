//! Chance as Python makes it (the Mersenne Twister), so that the same seed gives the same choice.

const N: usize = 624;
const M: usize = 397;

#[derive(Clone)]
pub struct Dice {
    state: [u32; N],
    at: usize,
}

impl Dice {
    /// `random.Random(seed)` for a small number.
    pub const fn new(seed: u32) -> Dice {
        let mut state = [0u32; N];
        state[0] = 19_650_218;
        let mut n = 1;
        while n < N {
            let last = state[n - 1];
            state[n] = 1_812_433_253u32
                .wrapping_mul(last ^ last >> 30)
                .wrapping_add(n as u32);
            n += 1;
        }
        let (mut i, mut k) = (1, 0);
        while k < N {
            let last = state[i - 1];
            state[i] = (state[i] ^ (last ^ last >> 30).wrapping_mul(1_664_525)).wrapping_add(seed);
            i += 1;
            if i == N {
                state[0] = state[N - 1];
                i = 1;
            }
            k += 1;
        }
        k = 1;
        while k < N {
            let last = state[i - 1];
            state[i] =
                (state[i] ^ (last ^ last >> 30).wrapping_mul(1_566_083_941)).wrapping_sub(i as u32);
            i += 1;
            if i == N {
                state[0] = state[N - 1];
                i = 1;
            }
            k += 1;
        }
        state[0] = 0x8000_0000;
        Dice { state, at: N }
    }

    /// Another one each time.
    pub fn thrown() -> Dice {
        use std::hash::{BuildHasher, Hasher};
        // The standard library gets the keys of its tables from Windows
        Dice::new(std::hash::RandomState::new().build_hasher().finish() as u32)
    }

    const fn word(&mut self) -> u32 {
        if self.at == N {
            let mut n = 0;
            while n < N {
                let mixed = self.state[n] & 0x8000_0000 | self.state[(n + 1) % N] & 0x7fff_ffff;
                let odd = if mixed & 1 == 1 { 0x9908_b0df } else { 0 };
                self.state[n] = self.state[(n + M) % N] ^ mixed >> 1 ^ odd;
                n += 1;
            }
            self.at = 0;
        }
        let mut y = self.state[self.at];
        self.at += 1;
        y ^= y >> 11;
        y ^= y << 7 & 0x9d2c_5680;
        y ^= y << 15 & 0xefc6_0000;
        y ^ y >> 18
    }

    /// `getrandbits(many)`, for 1 to 64.
    pub const fn bits(&mut self, many: u32) -> u64 {
        if many <= 32 {
            return (self.word() >> (32 - many)) as u64;
        }
        let low = self.word() as u64;
        low | ((self.word() >> (64 - many)) as u64) << 32
    }

    /// `randrange(n)`
    pub fn below(&mut self, n: usize) -> usize {
        let many = usize::BITS - n.leading_zeros();
        if many == 0 {
            return 0;
        }
        loop {
            let one = self.bits(many) as usize;
            if one < n {
                return one;
            }
        }
    }

    /// `choice(all)`
    pub fn choice<'a, T>(&mut self, all: &'a [T]) -> Option<&'a T> {
        let n = self.below(all.len());
        all.get(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_chance_of_python() {
        // random.seed(5); [random.getrandbits(8), random.getrandbits(62), random.randrange(10), random.choice("abcdef")]
        let mut dice = Dice::new(5);
        let got = (
            dice.bits(8),
            dice.bits(62),
            dice.below(10),
            dice.choice(b"abcdef").copied(),
        );
        assert_eq!(format!("{got:?}"), include_str!("../tests/dice.txt").trim());
    }
}
