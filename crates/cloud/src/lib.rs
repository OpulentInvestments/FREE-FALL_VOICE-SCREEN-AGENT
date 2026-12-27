//! The AI providers: who there is, where they are, and the keys. What is asked there comes later in this crate.

pub mod error;
pub mod foundry;
pub mod keys;
pub mod office;
pub mod providers;
mod tables;

pub use error::Trouble;
pub use providers::{Provider, RECOMMENDED, at_home, endpoint, provider, recommended, valid_model};
