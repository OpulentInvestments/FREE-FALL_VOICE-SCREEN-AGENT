//! Writing what the user says: a sentence with “type …”, or everything until they say “stop dictation”.

use crate::Desk;

#[derive(Default)]
pub struct Dictation {}

impl Desk {
    /// Every word is written down now.
    pub fn dictation_on(&self) -> bool {
        false
    }

    /// Whether this phrase is written, or changes what was written.
    pub(crate) fn dictation_hear(&mut self, _text: &str) -> bool {
        false
    }

    pub(crate) fn dictation_stop(&mut self) {}
}
