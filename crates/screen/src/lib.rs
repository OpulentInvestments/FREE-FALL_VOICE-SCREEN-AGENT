//! What is on the screen: windows, the controls in them, and pictures of them. Everything is in physical pixels, and nothing here changes
//! anything, apart from what `tree` does to a control when it is told to.

pub mod dots;
pub mod picture;
pub mod reader;

#[cfg(windows)]
pub mod access;
#[cfg(windows)]
pub mod browser;
#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
pub mod caret;
#[cfg(windows)]
pub mod form;
#[cfg(windows)]
pub mod glance;
#[cfg(windows)]
pub mod lens;
#[cfg(windows)]
pub mod roll;
#[cfg(windows)]
pub mod tree;
#[cfg(windows)]
pub mod windows;

/// Something could not be read: the window is gone, or its app does not answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unseen(pub String);

impl Unseen {
    pub fn new(why: &str) -> Unseen {
        Unseen(why.to_owned())
    }
}

impl std::fmt::Display for Unseen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unseen {}

#[cfg(windows)]
impl From<::windows::core::Error> for Unseen {
    fn from(error: ::windows::core::Error) -> Unseen {
        Unseen(format!("Windows says {:08x}", error.code().0))
    }
}

pub type Seen<T> = Result<T, Unseen>;
