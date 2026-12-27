//! How the app looks on the screen: the blossom, its pill, the pointer, the pen, capsules, rings and everything that is drawn.
//!
//! Only shapes and colours, no windows. All of it is painted here, there are no pictures.

pub mod colour;
pub mod colours;
pub mod geometry;
pub mod kit;
pub mod look;
#[cfg(windows)]
pub mod paint;
pub mod path;
pub mod raster;
mod stroke;
mod tables;
#[cfg(windows)]
pub mod text;

pub use colour::{BLACK, Colour, WHITE, between, hex, rgb, rgba};
pub use geometry::{Area, Point, Rect, area, at, rect};
pub use path::Path;
