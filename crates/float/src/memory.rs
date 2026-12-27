//! A stage that only exists in memory: for tests. Its windows can be looked at, and nothing appears on the screen.

use crate::stage::{Front, Monitor, Piece, Shape, Stage};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use xenode_glass::{
    Area, Point, area, at,
    paint::{Canvas, Painter, Picture},
};

#[derive(Default)]
pub struct Window {
    pub area: Area,
    pub shown: bool,
    pub canvas: Option<Canvas>,
}

/// What a test can see and set.
pub struct World {
    pub monitors: Vec<Monitor>,
    pub pointer: Point,
    /// Where the pointer was put, in pixels.
    pub moved: Vec<(i32, i32)>,
    pub dressed: bool,
    /// Whether Windows lets the pointer be dressed, and lets windows be kept out of pictures.
    pub dresses: bool,
    pub protects: bool,
    pub escape: bool,
    pub windows: BTreeMap<Piece, Window>,
    /// From the lowest to the highest.
    pub order: Vec<Piece>,
    pub shapes: BTreeMap<Piece, Shape>,
    pub titles: BTreeMap<Piece, String>,
    /// The one that goes with the mouse.
    pub drags: Option<Piece>,
    pub focus: Option<Piece>,
    pub front: Front,
    /// Windows that have got the keyboard back.
    pub given: Vec<isize>,
    pub below: Option<Picture>,
    pub clipboard: String,
}

#[derive(Clone)]
pub struct Memory(pub Rc<RefCell<World>>);

impl Memory {
    /// With one screen of this size, whose pixels are `ratio` times as small.
    pub fn new(wide: i32, high: i32, ratio: f64) -> Memory {
        Memory(Rc::new(RefCell::new(World {
            monitors: vec![Monitor::new(
                [0, 0, wide, high],
                [0, 0, wide, high - 48],
                ratio,
            )],
            pointer: at(300.0, 400.0),
            moved: Vec::new(),
            dressed: false,
            dresses: true,
            protects: true,
            escape: false,
            windows: BTreeMap::new(),
            order: Vec::new(),
            shapes: BTreeMap::new(),
            titles: BTreeMap::new(),
            drags: None,
            focus: None,
            front: Front {
                window: 77,
                own: false,
                film: false,
            },
            given: Vec::new(),
            below: None,
            clipboard: String::new(),
        })))
    }

    pub fn shown(&self, piece: Piece) -> bool {
        self.0
            .borrow()
            .windows
            .get(&piece)
            .is_some_and(|one| one.shown)
    }

    pub fn area(&self, piece: Piece) -> Area {
        self.0
            .borrow()
            .windows
            .get(&piece)
            .map_or(Area::default(), |one| one.area)
    }

    pub fn picture(&self, piece: Piece) -> Option<Picture> {
        let world = self.0.borrow();
        world
            .windows
            .get(&piece)?
            .canvas
            .as_ref()
            .map(Canvas::picture)
    }

    /// Whether a click at this place of the window would land on it: something is painted there.
    pub fn catches(&self, piece: Piece, x: f64, y: f64) -> bool {
        let world = self.0.borrow();
        let ratio = world.monitors[0].ratio;
        world.windows.get(&piece).is_some_and(|one| {
            one.shown
                && one.canvas.as_ref().is_some_and(|canvas| {
                    let (x, y) = ((x * ratio) as i32, (y * ratio) as i32);
                    canvas.whole().contains(x, y)
                        && canvas.dots()[(y * canvas.wide + x) as usize] >> 24 > 0
                })
        })
    }
}

impl Stage for Memory {
    fn monitors(&self) -> Vec<Monitor> {
        self.0.borrow().monitors.clone()
    }

    fn pointer(&self) -> Point {
        self.0.borrow().pointer
    }

    fn move_pointer(&mut self, x: i32, y: i32) {
        let mut world = self.0.borrow_mut();
        world.moved.push((x, y));
        world.pointer = at(x as f64, y as f64);
    }

    fn dress(&mut self, _: f64) -> bool {
        let mut world = self.0.borrow_mut();
        world.dressed = world.dresses;
        world.dressed
    }

    fn undress(&mut self, _: bool) {
        self.0.borrow_mut().dressed = false;
    }

    fn escape_is_down(&self) -> bool {
        self.0.borrow().escape
    }

    fn show(&mut self, piece: Piece) -> bool {
        let mut world = self.0.borrow_mut();
        if !world.protects {
            return false;
        }
        if !world.order.contains(&piece) {
            world.order.push(piece);
        }
        world.windows.entry(piece).or_default().shown = true;
        true
    }

    fn hide(&mut self, piece: Piece) {
        let mut world = self.0.borrow_mut();
        world.order.retain(|one| *one != piece);
        if let Some(window) = world.windows.get_mut(&piece) {
            window.shown = false;
            window.canvas = None;
        }
    }

    fn shown(&self, piece: Piece) -> bool {
        Memory::shown(self, piece)
    }

    fn place(&mut self, piece: Piece, area: Area) {
        let mut world = self.0.borrow_mut();
        let window = world.windows.entry(piece).or_default();
        if (window.area.w, window.area.h) != (area.w, area.h) {
            window.canvas = None;
        }
        window.area = area;
    }

    fn raise(&mut self, piece: Piece) {
        let mut world = self.0.borrow_mut();
        world.order.retain(|one| *one != piece);
        world.order.push(piece);
    }

    fn title(&mut self, piece: Piece, title: &str) {
        self.0.borrow_mut().titles.insert(piece, title.to_owned());
    }

    fn badge(&mut self, _: Piece, _: &str) {}

    fn drag(&mut self, piece: Piece) {
        self.0.borrow_mut().drags = Some(piece);
    }

    fn dragged(&mut self, piece: Piece) -> Area {
        self.area(piece)
    }

    fn ratio(&self, _: Piece) -> f64 {
        self.0.borrow().monitors[0].ratio
    }

    fn paint(&mut self, piece: Piece, part: Area, draw: &mut dyn FnMut(&mut Painter)) {
        let mut world = self.0.borrow_mut();
        let ratio = world.monitors[0].ratio;
        let Some(window) = world.windows.get_mut(&piece) else {
            return;
        };
        let size = |value: i32| (value as f64 * ratio).round() as i32;
        let (wide, high) = (size(window.area.w), size(window.area.h));
        let part = match window.canvas {
            Some(_) => {
                let (x, y) = (
                    (part.x as f64 * ratio) as i32,
                    (part.y as f64 * ratio) as i32,
                );
                area(x, y, size(part.w) + 2, size(part.h) + 2)
            }
            None => area(0, 0, wide, high),
        };
        if window.canvas.is_none() {
            window.canvas = Canvas::new(wide, high).ok();
        }
        if let Some(canvas) = &mut window.canvas {
            canvas.paint(part, ratio, draw);
        }
    }

    fn shape(&mut self, piece: Piece, shape: Shape) {
        self.0.borrow_mut().shapes.insert(piece, shape);
    }

    fn focus(&mut self, piece: Piece) {
        self.0.borrow_mut().focus = Some(piece);
    }

    fn front(&self) -> Front {
        let world = self.0.borrow();
        let own = world.front.own
            || world
                .focus
                .is_some_and(|piece| world.order.contains(&piece));
        Front { own, ..world.front }
    }

    fn focus_window(&mut self, window: isize) {
        let mut world = self.0.borrow_mut();
        world.given.push(window);
        world.focus = None;
    }

    fn below(&self, _: Area) -> Option<Picture> {
        self.0.borrow().below.clone()
    }

    fn caret(&mut self, _: Piece, _: Point, _: f64) {}

    fn blink(&self) -> f64 {
        0.53
    }

    fn copy(&mut self, text: &str) {
        self.0.borrow_mut().clipboard = text.to_owned();
    }

    fn paste(&self) -> String {
        self.0.borrow().clipboard.clone()
    }
}
