//! The AI providers: who there is, where they are, the keys, and everything that is asked there. And the office with the accounts of the plan.

pub mod client;
pub mod error;
pub mod exchange;
pub mod fetch;
pub mod foundry;
mod http;
pub mod keys;
pub mod line;
pub mod office;
pub mod providers;
pub mod sight;
pub mod socket;
mod tables;

pub use error::Trouble;
pub use providers::{Provider, RECOMMENDED, at_home, endpoint, provider, recommended, valid_model};
