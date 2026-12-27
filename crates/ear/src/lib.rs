//! The process that listens. It gets the sound of the microphone from the desk, a tenth of a second at a time, finds each phrase in it and has it
//! written down: by Sarvam, by a speech server, or by the speech model on this PC, for English and the languages of India alike.
//!
//! The desk owns the microphone and everything that is done. Nothing heard is kept or logged.
#![cfg(windows)]

pub mod away;
pub mod ear;
pub mod here;
pub mod line;
pub mod names;
pub mod pc;
pub mod phrase;
pub mod sarvam;
pub mod serve;
pub mod server;
pub mod wire;
