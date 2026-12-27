//! How much memory a program takes. Python lets it take all that there is; here it gets an error before the PC stands still.

use crate::{
    kind::Kind,
    value::{Do, Stop},
};
use std::time::{Duration, Instant};

/// So many bytes may come on top of what was there when it began.
const MOST: usize = 2 << 30;

pub struct Memory {
    first: usize,
    looked: Instant,
}

#[cfg(windows)]
fn taken() -> usize {
    use windows::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut all = PROCESS_MEMORY_COUNTERS::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: Windows fills a structure of ours, whose size it is told.
    match unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut all, size) }.as_bool() {
        true => all.PagefileUsage,
        false => 0,
    }
}

#[cfg(not(windows))]
fn taken() -> usize {
    0
}

impl Memory {
    pub fn new() -> Memory {
        Memory {
            first: taken(),
            looked: Instant::now(),
        }
    }

    /// Looks now and then whether it is too much.
    pub fn look(&mut self) -> Do<()> {
        if self.looked.elapsed() < Duration::from_millis(5) {
            return Ok(());
        }
        self.looked = Instant::now();
        if taken() > self.first + MOST {
            return Err(Stop::new(Kind::MemoryError, ""));
        }
        Ok(())
    }
}
