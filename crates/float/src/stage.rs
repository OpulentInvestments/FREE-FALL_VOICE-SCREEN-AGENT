//! What the pieces need from the system: screens, windows, the pointer. Windows itself is one stage, the tests have another.

use xenode_glass::{
    Area, Point, at,
    geometry::nearest,
    paint::{Painter, Picture},
};

/// A screen. Its corner is in pixels, its size and everything on it in steps of `ratio` pixels, as Qt counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    pub area: Area,
    /// Without the taskbar.
    pub work: Area,
    pub ratio: f64,
}

impl Monitor {
    /// From the numbers of Windows: left, top, right, bottom in pixels.
    pub fn new(whole: [i32; 4], work: [i32; 4], ratio: f64) -> Monitor {
        let step = |pixels: i32| nearest(pixels as f64 / ratio);
        let of = |r: [i32; 4]| Area {
            x: step(r[0] - whole[0]) + whole[0],
            y: step(r[1] - whole[1]) + whole[1],
            w: step(r[2] - r[0]),
            h: step(r[3] - r[1]),
        };
        Monitor {
            area: of(whole),
            work: of(work),
            ratio,
        }
    }

    /// How large everything is here: 1 on a screen of 1080 lines.
    pub fn k(self) -> f64 {
        (self.area.h as f64 / 1080.0).clamp(0.9, 1.7)
    }

    /// In pixels of the screen.
    pub fn physical(self, p: Point) -> (i32, i32) {
        let one = |value: f64, corner: i32| {
            (corner as f64 + (value - corner as f64) * self.ratio).round_ties_even() as i32
        };
        (one(p.x, self.area.x), one(p.y, self.area.y))
    }

    /// The pixels of a window with this place: left, top, width, height.
    pub fn pixels(self, r: Area) -> Area {
        let one = |value: i32, corner: i32| nearest((value - corner) as f64 * self.ratio) + corner;
        Area {
            x: one(r.x, self.area.x),
            y: one(r.y, self.area.y),
            w: nearest(r.w as f64 * self.ratio),
            h: nearest(r.h as f64 * self.ratio),
        }
    }

    fn holds(self, x: f64, y: f64) -> bool {
        let (a, r) = (self.area, self.ratio);
        (0.0..a.w as f64 * r).contains(&(x - a.x as f64))
            && (0.0..a.h as f64 * r).contains(&(y - a.y as f64))
    }

    fn logical(self, x: f64, y: f64) -> Point {
        let a = self.area;
        at(
            a.x as f64 + (x - a.x as f64) / self.ratio,
            a.y as f64 + (y - a.y as f64) / self.ratio,
        )
    }
}

/// From pixels of the screen to places. None when no screen is there.
pub fn logical(all: &[Monitor], x: f64, y: f64) -> Option<Point> {
    all.iter()
        .find(|one| one.holds(x, y))
        .map(|one| one.logical(x, y))
}

/// The screen at this place, or the first one.
pub fn screen_at(all: &[Monitor], p: Point) -> Monitor {
    let (x, y) = p.rounded();
    all.iter()
        .find(|one| one.area.contains(x, y))
        .or(all.first())
        .copied()
        .unwrap_or(Monitor::new([0, 0, 1920, 1080], [0, 0, 1920, 1040], 1.0))
}

/// The windows there are. Each one is only there once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Piece {
    /// The blossom and its pill. Nothing can be clicked on it.
    Pill,
    /// The round button in the pill.
    Stop,
    /// What can be clicked besides that button: the blossom and the words. It cannot be seen.
    Catch,
    Field,
    Caption,
    /// The clear glass over one of the screens.
    Glass(usize),
    /// Numbers and the grid over one of the screens.
    Numbers(usize),
    /// Where passwords are asked for.
    Secret,
    /// The settings, or the welcome.
    Sheet,
    /// A list that is open on it.
    List,
    /// The menu of the tray.
    Menu,
    /// A few words about what the mouse is on.
    Tip,
}

impl Piece {
    /// Every click goes through it.
    pub fn through(self) -> bool {
        matches!(
            self,
            Piece::Pill | Piece::Caption | Piece::Glass(_) | Piece::Numbers(_) | Piece::Tip
        )
    }

    /// It can have the keyboard.
    pub fn takes_keys(self) -> bool {
        matches!(self, Piece::Field | Piece::Sheet | Piece::Menu)
    }

    /// An ordinary window: it lies among the others, stands in the taskbar, and gets the keyboard with a click.
    pub fn ordinary(self) -> bool {
        self == Piece::Sheet
    }

    /// How it is called for those who have it read to them.
    pub fn name(self) -> &'static str {
        match self {
            Piece::Stop => "Stop",
            Piece::Catch => "Type something",
            _ => crate::PRODUCT,
        }
    }
}

/// How the pointer looks over something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Arrow,
    Hand,
    Text,
}

/// The window in front.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Front {
    pub window: isize,
    /// It is one of ours.
    pub own: bool,
    /// A film or a game: it covers the whole screen on which the blossom is, without a frame.
    pub film: bool,
}

pub trait Stage {
    /// The screens have changed.
    fn look_again(&mut self) {}
    /// The main screen is the first one.
    fn monitors(&self) -> Vec<Monitor>;
    /// Where the pointer of Windows is.
    fn pointer(&self) -> Point;
    /// Put it there, in pixels.
    fn move_pointer(&mut self, x: i32, y: i32);
    /// The pointer of Windows looks like the one of the agent. False when Windows does not want that.
    fn dress(&mut self, ratio: f64) -> bool;
    /// It looks as usual again. `always`: also when it was somebody else who has changed it.
    fn undress(&mut self, always: bool);
    fn escape_is_down(&self) -> bool;

    /// Show a window, but only when Windows keeps it out of pictures of the screen. Whether it is shown.
    fn show(&mut self, piece: Piece) -> bool;
    fn hide(&mut self, piece: Piece);
    fn shown(&self, piece: Piece) -> bool;
    fn place(&mut self, piece: Piece, area: Area);
    /// Before all others.
    fn raise(&mut self, piece: Piece);
    /// What the taskbar calls it.
    fn title(&mut self, piece: Piece, title: &str);
    /// Its sign in the taskbar: the blossom in these colours.
    fn badge(&mut self, piece: Piece, set: &str);
    /// From now on it goes with the mouse, until its button is let go.
    fn drag(&mut self, piece: Piece);
    /// Where it is now, after it went with the mouse.
    fn dragged(&mut self, piece: Piece) -> Area;
    /// How many pixels one step is there.
    fn ratio(&self, piece: Piece) -> f64;
    /// Paint a part of a window, in its own places.
    fn paint(&mut self, piece: Piece, part: Area, draw: &mut dyn FnMut(&mut Painter));
    fn shape(&mut self, piece: Piece, shape: Shape);
    /// The keyboard goes to this window.
    fn focus(&mut self, piece: Piece);

    fn front(&self) -> Front;
    /// The keyboard goes back to a window of somebody else. Nothing happens when it is closed.
    fn focus_window(&mut self, window: isize);
    /// The colours below this place, in 14 x 4 dots. Our own windows are not in it.
    fn below(&self, area: Area) -> Option<Picture>;
    /// Where the caret is, for whatever helps with typing Tamil or Chinese.
    fn caret(&mut self, piece: Piece, at: Point, high: f64);
    /// Seconds in which the caret is there, and then away. 0: it does not blink.
    fn blink(&self) -> f64;
    fn copy(&mut self, text: &str);
    fn paste(&self) -> String;
}
