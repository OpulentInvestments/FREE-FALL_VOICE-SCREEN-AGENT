//! An invented Windows. Windows, pages with fields and buttons, a browser with tabs, Notepad, keys, a pointer, and a clock that only goes on when
//! somebody waits. A task works on it as on a real screen, and everything that it does is written down.
//!
//! A piece is told in JSON: the windows, the pages, and what happens when something is pressed. The Python app has played
//! the same pieces on the same stage, so its recordings can be compared line by line (`play`).
#![cfg(windows)]

pub mod chess;
mod editor;
mod form;
mod paint;
pub mod play;
pub mod shapes;
mod stage;
mod world;

pub use editor::Editor;
pub use shapes::Shape;
pub use stage::{Effect, Frame, Page, Piece, Rule, Site, TabTold, Way, WindowTold};
pub use world::Theatre;
