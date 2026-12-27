//! What the real PC brings along for listening: Silero, the speech model and the recogniser of Windows.

use crate::{
    ear::Detector,
    here::{Model, Recogniser, Tools},
    serve::Told,
};
use std::{io, sync::Arc};
use xenode_sound::{
    Problem,
    indic::{self, Indic, Read},
    silero::Silero,
    windows::{Kind, Windows},
};

fn told(problem: Problem) -> io::Error {
    io::Error::other(problem.0)
}

impl Detector for Silero {
    fn speech(&mut self, frame: &[u8], active: bool) -> io::Result<bool> {
        Silero::speech(self, frame, active).map_err(told)
    }
    fn reset(&mut self) {
        Silero::reset(self);
    }
}

impl Model for Indic {
    fn read(&mut self, pcm: &[u8], names: &[String]) -> io::Result<Read> {
        Indic::read(self, pcm, names).map_err(told)
    }
}

impl Recogniser for Windows {
    fn heard(&mut self, kind: Kind, pcm: &[u8]) -> (String, f64) {
        Windows::heard(self, kind, pcm)
    }
}

/// This PC.
struct Pc(Told);

pub fn tools(told: Told) -> Arc<dyn Tools> {
    Arc::new(Pc(told))
}

impl Tools for Pc {
    fn detector(&self) -> io::Result<Box<dyn Detector>> {
        Ok(Box::new(Silero::new().map_err(told)?))
    }

    fn there(&self) -> bool {
        indic::there()
    }

    fn model(&self, slow: bool) -> io::Result<Box<dyn Model>> {
        let mut model = Indic::new(slow, &self.0.language).map_err(told)?;
        let (apps, asked) = (self.0.apps.clone(), self.0.asked.clone());
        model.words.clone_from(&self.0.words);
        model.apps = Box::new(move || apps());
        model.asked = Box::new(move || asked());
        Ok(Box::new(model))
    }

    fn recogniser(&self) -> Box<dyn Recogniser> {
        Box::new(Windows::new(&self.0.called))
    }
}
