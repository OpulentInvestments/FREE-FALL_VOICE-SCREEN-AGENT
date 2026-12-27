//! A window as Windows describes it. The rules only read it; finding and moving windows is done elsewhere.

use serde::{Deserialize, Serialize};

/// left, top, right, bottom in physical pixels
pub type Area = [i32; 4];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    pub hwnd: isize,
    pub title: String,
    /// The class of the window.
    pub cls: String,
    /// The file of its program, in small letters: "msedge.exe".
    pub exe: String,
    pub pid: u32,
    pub rect: Area,
}

impl Window {
    /// "msedge" for "msedge.exe"
    pub fn app(&self) -> &str {
        self.exe.strip_suffix(".exe").unwrap_or(&self.exe)
    }
}
