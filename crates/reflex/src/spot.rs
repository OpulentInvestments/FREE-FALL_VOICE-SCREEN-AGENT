//! Things on the screen, as a program gets them.

use crate::{
    colour::Color,
    dots::{Dots, ground},
    parts::line_of,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};
use xenode_py::number::round;
use xenode_screen::{
    picture::Box4,
    reader::{Reader, Unread},
};

/// What was found in one look. It is read all at once, as soon as somebody wants the text of one of them.
pub struct Found {
    px: Dots,
    /// Where this part of the window begins.
    left: i32,
    top: i32,
    /// Turns dots of the window into those of the picture that the AI has seen.
    scale: (f64, f64),
    boxes: Vec<Box4>,
    texts: RefCell<Option<Vec<String>>>,
    reader: Option<Arc<dyn Reader>>,
}

/// A thing on the screen: its middle, its size, its colour, and what is written in it. Places are those of the picture that the AI has.
pub struct Spot {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
    /// Where it is in the part that was looked at, in dots.
    pub inner: Box4,
    /// When it lit up, in seconds after the beginning.
    pub t: f64,
    found: Rc<Found>,
    /// Which one of the look it is.
    nth: usize,
    shade: RefCell<Option<Color>>,
    text: Option<String>,
}

impl Found {
    pub(crate) fn new(
        px: Dots,
        (left, top): (i32, i32),
        scale: (f64, f64),
        boxes: Vec<Box4>,
        reader: Option<Arc<dyn Reader>>,
    ) -> Rc<Found> {
        Rc::new(Found {
            px,
            left,
            top,
            scale,
            boxes,
            texts: RefCell::new(None),
            reader,
        })
    }

    fn read(&self) -> Result<(), Unread> {
        let lines: Vec<Option<Dots>> = self
            .boxes
            .iter()
            .map(|one| line_of(self.px.view().cut(*one)))
            .collect();
        let views: Vec<_> = lines.iter().flatten().map(Dots::view).collect();
        // Nothing to read is no reason to ask
        *self.texts.borrow_mut() = Some(vec![String::new(); lines.len()]);
        let read = match &self.reader {
            Some(reader) if !views.is_empty() => reader.lines(&views, false)?,
            _ => vec![],
        };
        let mut read = read.into_iter();
        let mut line =
            |one: &Option<Dots>| one.as_ref().and_then(|_| read.next()).unwrap_or_default();
        *self.texts.borrow_mut() = Some(lines.iter().map(&mut line).collect());
        Ok(())
    }
}

impl Spot {
    /// `shade`, `text`: when they are known already.
    pub(crate) fn new(
        found: &Rc<Found>,
        nth: usize,
        inner: Box4,
        shade: Option<Color>,
        text: Option<String>,
        t: f64,
    ) -> Rc<Spot> {
        let [l, u, r, b] = inner;
        let (across, down) = found.scale;
        let edge = |at: i32, from: i32, k: f64| round((at + from) as f64 * k);
        let (left, top) = (edge(l, found.left, across), edge(u, found.top, down));
        let (right, bottom) = (edge(r, found.left, across), edge(b, found.top, down));
        let middle =
            |a: i32, b: i32, from: i32, k: f64| round((from as f64 + (a + b) as f64 / 2.0) * k);
        Rc::new(Spot {
            x: middle(l, r, found.left, across),
            y: middle(u, b, found.top, down),
            w: (right - left).max(1),
            h: (bottom - top).max(1),
            left,
            top,
            right,
            bottom,
            inner,
            t,
            found: found.clone(),
            nth,
            shade: RefCell::new(shade),
            text,
        })
    }

    /// A part of it, with this text.
    pub(crate) fn part(&self, inner: Box4, text: String) -> Rc<Spot> {
        Spot::new(&self.found, self.nth, inner, None, Some(text), 0.0)
    }

    pub fn text(&self) -> Result<String, Unread> {
        if self.known().is_none() {
            self.found.read()?;
        }
        Ok(self.known().unwrap_or_default())
    }

    /// What is written in it, when somebody has read it already.
    pub fn known(&self) -> Option<String> {
        let read = self.found.texts.borrow();
        self.text
            .clone()
            .or_else(|| read.as_ref()?.get(self.nth).cloned())
    }

    pub fn color(&self) -> Color {
        *self
            .shade
            .borrow_mut()
            .get_or_insert_with(|| Color::of(ground(self.found.px.view().cut(self.inner))))
    }

    pub fn size(&self) -> i64 {
        self.w * self.h
    }

    /// The same thing in another look.
    pub fn same(&self, other: &Spot) -> bool {
        let far = |a: i64, b: i64| (a - b).abs();
        far(self.x, other.x).max(far(self.y, other.y)) <= 6
            && far(self.w, other.w).max(far(self.h, other.h)) as f64
                <= (0.3 * self.w as f64).max(8.0)
    }
}

/// As it is printed.
impl std::fmt::Display for Spot {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Spot { x, y, w, h, .. } = self;
        write!(f, "({x},{y} {w}x{h} {}", self.color().name())?;
        match self.known().filter(|text| !text.is_empty()) {
            Some(text) => write!(f, " \"{text}\")"),
            None => write!(f, ")"),
        }
    }
}
