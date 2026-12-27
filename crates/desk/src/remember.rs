//! What the user wants to be remembered, and commands of their own.

use crate::Desk;

#[derive(Default)]
pub struct Remember {}

impl Desk {
    /// The other half of a sentence is still to come.
    pub fn remember_on(&self) -> bool {
        false
    }

    /// Whether this phrase was about what is remembered.
    pub(crate) fn remember_hear(&mut self, _text: &str) -> bool {
        false
    }

    pub(crate) fn remember_stop(&mut self) {}
}
