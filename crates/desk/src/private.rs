//! Passwords, codes and user names by voice. What is said here stays on this PC: neither the AI nor the log gets it.

use crate::Desk;
use serde_json::Value;

#[derive(Default)]
pub struct Private {}

impl Desk {
    /// Something secret may be said now. Every phrase is for this.
    pub fn private_on(&self) -> bool {
        false
    }

    /// Whether the next words are a password or a code: they have said “My password is …” and took a breath.
    pub(crate) fn private_about_to(&self) -> bool {
        false
    }

    /// One phrase while something secret is said.
    pub(crate) fn private_take(&mut self, _text: &str) {}

    /// Whether this phrase asks for something about logins.
    pub(crate) fn private_hear(&mut self, _text: &str) -> bool {
        false
    }

    /// Letters, digits, “my password is …”: whether it was taken care of here. `last`: what was heard just before.
    pub(crate) fn private_spoken(&mut self, _text: &str, _last: &str) -> bool {
        false
    }

    /// The task process has written something that was read out.
    pub(crate) fn private_written(&mut self, _event: &Value) {}

    pub(crate) fn private_stop(&mut self) {}
}
