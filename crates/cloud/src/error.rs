//! What can go wrong, in words that may be shown.

use std::fmt;

/// `text` is safe to show and to say. `code` is a fixed word for the log. `detail` is for the person who sets it up, and never holds a value
/// from a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub text: String,
    pub code: &'static str,
    pub http: Option<u16>,
    /// Seconds that the provider asked us to wait.
    pub retry: Option<u64>,
    pub detail: String,
    /// It never got an answer, so it may be tried again.
    pub lost: bool,
}

impl Trouble {
    pub fn new(text: &str, code: &'static str) -> Trouble {
        Trouble {
            text: text.to_owned(),
            code,
            http: None,
            retry: None,
            detail: text.to_owned(),
            lost: false,
        }
    }

    pub fn refused(text: &str) -> Trouble {
        Trouble::new(text, "refused")
    }

    pub fn detail(mut self, detail: &str) -> Trouble {
        self.detail = detail.to_owned();
        self
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for Trouble {}

pub const USED_UP: &str = "Your credits are used up. Say “buy credits”, or “I have a promo code”. Opening, scrolling and typing still work.";
pub const NOT_CONNECTED: &str =
    "This PC is not connected to your account any more. Say “connect my account”.";
pub const NO_ACCESS: &str = "My access to the planner is gone. Somebody has to set it up again on this PC. Opening, scrolling and typing still work.";
