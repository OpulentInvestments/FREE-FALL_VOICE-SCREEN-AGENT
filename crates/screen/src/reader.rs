//! Whoever reads what is written in a picture, on this PC. The networks that do it are somewhere else, and in a test somebody invents them.

use crate::{dots::View, picture::Box4};

/// Why nothing could be read.
pub type Unread = String;

pub trait Reader: Send + Sync {
    /// All that is written in a picture: each line of text, and where it stands. In reading order. `digits`: only numbers can be in it.
    fn texts(&self, picture: View, digits: bool) -> Result<Vec<(String, Box4)>, Unread>;
    /// What is written in pictures that hold one line each.
    fn lines(&self, pictures: &[View], digits: bool) -> Result<Vec<String>, Unread>;
}
