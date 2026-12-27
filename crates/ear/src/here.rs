//! What this PC can do by itself: with a speech model, or with the recogniser that Windows brings along.

use crate::ear::Detector;
use std::{io, sync::Arc};
use xenode_py::Str;
use xenode_sound::{indic::Read, windows::Kind};

/// A speech model on this PC.
pub trait Model: Send {
    /// The words of one phrase. `names`: those on the screen.
    fn read(&mut self, pcm: &[u8], names: &[String]) -> io::Result<Read>;
}

/// The recogniser of Windows. It knows a few words, not a language: the name of the app, “stop”, and letters, digits and signs for a password.
pub trait Recogniser: Send {
    /// The words, and how sure that is. Without it ("", 0).
    fn heard(&mut self, kind: Kind, pcm: &[u8]) -> (String, f64);
}

/// Everything that this PC brings along for listening. No sound leaves the computer in here.
pub trait Tools: Send + Sync {
    /// Tells a voice from silence.
    fn detector(&self) -> io::Result<Box<dyn Detector>>;
    /// Whether the speech model is on this PC.
    fn there(&self) -> bool;
    /// `slow`: with the processor alone.
    fn model(&self, slow: bool) -> io::Result<Box<dyn Model>>;
    fn recogniser(&self) -> Box<dyn Recogniser>;
}

/// What this PC does while the service is away, or when nothing may leave it.
pub struct Near {
    tools: Arc<dyn Tools>,
    has: bool,
    model: Option<Box<dyn Model>>,
    windows: Option<Box<dyn Recogniser>>,
}

impl Near {
    pub fn new(tools: Arc<dyn Tools>) -> Near {
        let has = tools.there();
        Near {
            model: None,
            windows: (!has).then(|| tools.recogniser()),
            has,
            tools,
        }
    }

    /// The speech model on this PC, when there is one. It is loaded when it is needed for the first time.
    pub fn whole(&mut self) -> Option<&mut Box<dyn Model>> {
        if self.has && self.model.is_none() {
            match self.tools.model(false).or_else(|_| self.tools.model(true)) {
                Ok(model) => self.model = Some(model),
                Err(_) => {
                    self.has = false;
                    self.windows = Some(self.tools.recogniser());
                }
            }
        }
        self.model.as_mut()
    }

    /// The words, and how sure that is, with what Windows brings along.
    pub fn heard(&mut self, kind: Kind, pcm: &[u8]) -> (String, f64) {
        match &mut self.windows {
            Some(windows) => {
                let (text, sure) = windows.heard(kind, pcm);
                (text.replace("...", " ").squash(), sure)
            }
            None => (String::new(), 0.0),
        }
    }
}
