//! Everything that gives one after the other.

use crate::kind::Kind;

pub struct Stream {
    pub kind: Kind,
}

impl Stream {
    pub fn name(&self) -> &str {
        "<genexpr>"
    }
}
