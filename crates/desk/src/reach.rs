//! Numbers on everything that can be pressed, a grid for everything else, scrolling, and keys that are held.

use crate::Desk;
use serde_json::Value;

#[derive(Default)]
pub struct Reach {}

impl Desk {
    /// A number or a field is expected, or it scrolls.
    pub fn reach_on(&self) -> bool {
        false
    }

    /// Whether this phrase was for numbers, the grid, scrolling or a held key.
    pub(crate) fn reach_hear(&mut self, _text: &str) -> bool {
        false
    }

    /// Several things have the same name: they get numbers on the screen, for the user to choose.
    pub(crate) fn reach_show(&mut self, _rows: &Value) {}

    /// Numbers and the grid go away.
    pub(crate) fn reach_hide(&mut self) {}

    pub(crate) fn reach_stop(&mut self) {}
}
