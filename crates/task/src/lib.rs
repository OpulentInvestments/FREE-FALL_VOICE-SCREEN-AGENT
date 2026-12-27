//! The process that does one task. It is started ahead of time and waits; then it gets the task over the line, does it, tells what came of it,
//! and ends. So the desk can kill it at any moment, whatever it is doing.
//!
//! The line is standard input and output: one JSON object for each line. To the task: {"cmd": …}. From it: {"ev": …}. Nothing of a task ever
//! stands on a command line, where other programs could read it.
#![cfg(windows)]

pub mod control;
pub mod host;
pub mod order;
pub mod runs;
pub mod serve;
pub mod worker;

pub use control::Control;
pub use host::Host;
pub use order::{Order, Step};
pub use worker::Worker;
