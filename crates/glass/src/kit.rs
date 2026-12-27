//! The greys of the windows and the sizes of their words. Only what can be pressed or is chosen wears the picked colour.

pub use crate::tables::{DARK, HEAD, LIGHT, SMALL, TEXT, TITLE};
use crate::{
    colour::{Colour, hex},
    colours,
};

#[derive(Debug)]
pub struct Grey {
    pub back: &'static str,
    pub side: &'static str,
    pub card: &'static str,
    pub field: &'static str,
    pub line: &'static str,
    pub ink: &'static str,
    pub sub: &'static str,
    pub off: &'static str,
    pub over: &'static str,
    pub bad: &'static str,
}

/// The greys of today, the picked colour to fill something with (`main`, under white words), and the same as a line or as words (`lit`).
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub back: Colour,
    pub side: Colour,
    pub card: Colour,
    pub field: Colour,
    pub line: Colour,
    pub ink: Colour,
    pub sub: Colour,
    pub off: Colour,
    pub over: Colour,
    pub bad: Colour,
    pub main: Colour,
    pub lit: Colour,
}

pub fn tone(dark: bool, scheme: &str) -> Tone {
    let (grey, one) = (if dark { &DARK } else { &LIGHT }, colours::get(scheme));
    Tone {
        back: hex(grey.back),
        side: hex(grey.side),
        card: hex(grey.card),
        field: hex(grey.field),
        line: hex(grey.line),
        ink: hex(grey.ink),
        sub: hex(grey.sub),
        off: hex(grey.off),
        over: hex(grey.over),
        bad: hex(grey.bad),
        main: hex(one.main),
        lit: hex(if dark { one.work[1] } else { one.main }),
    }
}
