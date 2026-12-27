//! A painter with the ways of `QPainter`. It paints into a picture in memory, which a window shows or a test reads.

use crate::{
    colour::Colour,
    geometry::{Area, Point, Rect, area, at, nearest},
    path::Path,
    raster::{Shape, Way, over, premultiplied, steps, times},
    text::{self, Dots, Font, Hinting},
};
use std::{ffi::c_void, rc::Rc, sync::LazyLock};
use windows::{
    Win32::{Foundation::E_FAIL, Graphics::Gdi::*},
    core::Result,
};

/// What something is painted with. Places are those of the painter.
#[derive(Clone, Debug)]
pub enum Brush {
    Plain(Colour),
    /// From one point to another.
    Along(Point, Point, Vec<(f64, Colour)>),
    /// From the middle outwards.
    Around(Point, f64, Vec<(f64, Colour)>),
}

impl From<Colour> for Brush {
    fn from(colour: Colour) -> Brush {
        Brush::Plain(colour)
    }
}

#[derive(Clone, Debug)]
pub struct Pen {
    pub brush: Brush,
    pub width: f64,
    /// Round ends and round corners.
    pub round: bool,
}

/// A line with square ends.
pub fn pen(brush: impl Into<Brush>, width: f64) -> Pen {
    Pen {
        brush: brush.into(),
        width,
        round: false,
    }
}

/// A line with round ends and corners.
pub fn round(brush: impl Into<Brush>, width: f64) -> Pen {
    Pen {
        round: true,
        ..pen(brush, width)
    }
}

/// Pixels, blue first, already multiplied with their alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub wide: u32,
    pub high: u32,
    pub dots: Vec<u32>,
}

/// A picture in memory that Windows can show.
pub struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u32,
    pub wide: i32,
    pub high: i32,
}

impl Canvas {
    pub fn new(wide: i32, high: i32) -> Result<Canvas> {
        let (wide, high) = (wide.max(1), high.max(1));
        // SAFETY: the bitmap is made here with the size that is kept, and released in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits: *mut c_void = std::ptr::null_mut();
            let about = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: wide,
                    biHeight: -high,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let made = CreateDIBSection(Some(dc), &about, DIB_RGB_COLORS, &mut bits, None, 0);
            let bitmap = match made {
                Ok(one) if !bits.is_null() => one,
                _ => {
                    _ = DeleteDC(dc);
                    return Err(E_FAIL.into());
                }
            };
            let before = SelectObject(dc, bitmap.into());
            Ok(Canvas {
                dc,
                bitmap,
                before,
                bits: bits.cast(),
                wide,
                high,
            })
        }
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    pub fn whole(&self) -> Area {
        area(0, 0, self.wide, self.high)
    }

    /// Paint a part of it anew, in pixels. `scale`: how many pixels one step of the painter is.
    pub fn paint(&mut self, part: Area, scale: f64, draw: impl FnOnce(&mut Painter)) {
        let part = part.common(self.whole());
        if part.empty() {
            return;
        }
        // SAFETY: Windows may still be reading the bitmap for a window. Afterwards nobody else touches its pixels until this ends.
        let dots = unsafe {
            _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.wide * self.high) as usize)
        };
        for y in part.y..part.y + part.h {
            let from = (y * self.wide + part.x) as usize;
            dots[from..from + part.w as usize].fill(0);
        }
        draw(&mut Painter {
            dots,
            wide: self.wide,
            now: State {
                way: Way::default().scaled(scale, scale),
                opacity: 1.0,
                clip: Clip {
                    area: part,
                    mask: None,
                },
            },
            before: Vec::new(),
        });
    }

    /// All its pixels, line after line.
    pub fn dots(&self) -> &[u32] {
        // SAFETY: the bitmap has exactly that many pixels and lives as long as `self`.
        unsafe { std::slice::from_raw_parts(self.bits, (self.wide * self.high) as usize) }
    }

    pub fn picture(&self) -> Picture {
        Picture {
            wide: self.wide as u32,
            high: self.high as u32,
            dots: self.dots().to_vec(),
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: all three were made in `new` and are used by nobody else.
        unsafe {
            SelectObject(self.dc, self.before);
            _ = DeleteObject(self.bitmap.into());
            _ = DeleteDC(self.dc);
        }
    }
}

#[derive(Clone)]
struct Clip {
    area: Area,
    /// How much of each pixel in `area` may be painted.
    mask: Option<Rc<Vec<u8>>>,
}

#[derive(Clone)]
struct State {
    way: Way,
    opacity: f64,
    clip: Clip,
}

pub struct Painter<'a> {
    dots: &'a mut [u32],
    wide: i32,
    now: State,
    before: Vec<State>,
}

/// A brush with its colours ready, and how a pixel finds its place in it.
enum Ink<'a> {
    Plain(u32),
    /// The share at the pixel 0,0, and how much it grows from one pixel to the next, across and down.
    Along(Vec<u32>, f64, f64, f64),
    /// The way back from pixels, the middle and the radius, and the pixels that it can reach.
    Around(Vec<u32>, Way, Point, f64, Area),
    Picture(&'a Picture, Way, Rect, u32),
}

impl Ink<'_> {
    fn of(brush: &Brush, state: &State) -> Ink<'static> {
        let opacity = (state.opacity * 256.0) as u32;
        match brush {
            Brush::Plain(colour) => Ink::Plain(premultiplied(*colour, opacity)),
            Brush::Along(from, to, stops) => {
                let (d, back) = (*to - *from, state.way.back());
                let long = (d.x * d.x + d.y * d.y).max(1e-12);
                let share = |p: Point| ((p.x - from.x) * d.x + (p.y - from.y) * d.y) / long;
                let first = share(back.of(at(0.5, 0.5)));
                Ink::Along(
                    steps(stops, opacity),
                    first,
                    share(back.of(at(1.5, 0.5))) - first,
                    share(back.of(at(0.5, 1.5))) - first,
                )
            }
            Brush::Around(centre, radius, stops) => {
                let (all, radius) = (steps(stops, opacity), radius.max(1e-9));
                // One that ends in nothing does not have to be looked for further out
                let far = if all[1023] == 0 {
                    let wide = radius * state.way.scale() + 2.0;
                    Rect::around(state.way.of(*centre), wide, wide).whole()
                } else {
                    state.clip.area
                };
                Ink::Around(all, state.way.back(), *centre, radius, far)
            }
        }
    }

    /// The colour of a whole row, when it has only one.
    fn even(&self, y: i32) -> Option<u32> {
        match self {
            Ink::Plain(colour) => Some(*colour),
            Ink::Along(all, first, across, down) if across.abs() < 1e-9 => {
                Some(all[((first + down * y as f64).clamp(0.0, 1.0) * 1023.0 + 0.5) as usize])
            }
            _ => None,
        }
    }

    /// Give the colour of each pixel of a row, from `x` on.
    fn row(&self, y: i32, x: i32, many: usize, mut put: impl FnMut(usize, u32)) {
        let step = |t: f64| (t.clamp(0.0, 1.0) * 1023.0 + 0.5) as usize;
        match self {
            Ink::Plain(colour) => (0..many).for_each(|n| put(n, *colour)),
            Ink::Along(all, first, across, down) => {
                let from = first + across * x as f64 + down * y as f64;
                for n in 0..many {
                    put(n, all[step(from + across * n as f64)]);
                }
            }
            Ink::Around(all, back, centre, radius, _) => {
                let from = back.of(at(x as f64 + 0.5, y as f64 + 0.5)) - *centre;
                let (dx, dy) = (back.0[0], back.0[1]);
                let outside = all[1023];
                for n in 0..many {
                    let (a, b) = (from.x + dx * n as f64, from.y + dy * n as f64);
                    let far = a * a + b * b;
                    if far >= radius * radius {
                        put(n, outside);
                    } else {
                        put(n, all[step(far.sqrt() / radius)]);
                    }
                }
            }
            Ink::Picture(picture, back, r, opacity) => {
                let (w, h) = (picture.wide as i32, picture.high as i32);
                let dot = |x: i32, y: i32| {
                    picture.dots[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize]
                };
                for n in 0..many {
                    let p = back.of(at((x + n as i32) as f64 + 0.5, y as f64 + 0.5));
                    let u = (p.x - r.x) / r.w * w as f64 - 0.5;
                    let v = (p.y - r.y) / r.h * h as f64 - 0.5;
                    let (left, top) = (u.floor(), v.floor());
                    let (fx, fy) = (((u - left) * 256.0) as u32, ((v - top) * 256.0) as u32);
                    let (left, top) = (left as i32, top as i32);
                    let upper = blend(dot(left, top), dot(left + 1, top), fx);
                    let lower = blend(dot(left, top + 1), dot(left + 1, top + 1), fx);
                    let colour = blend(upper, lower, fy);
                    put(
                        n,
                        if *opacity >= 256 {
                            colour
                        } else {
                            times(colour, *opacity * 255 / 256)
                        },
                    );
                }
            }
        }
    }
}

/// One colour on a row. Where the cover is the same, many pixels are done at once.
fn even(row: &mut [u32], cover: &[u8], colour: u32) {
    let mut from = 0;
    while from < cover.len() {
        let share = cover[from];
        let many = cover[from..]
            .iter()
            .take_while(|one| **one == share)
            .count();
        let part = &mut row[from..from + many];
        let ink = times(colour, share as u32);
        match ink >> 24 {
            255 => part.fill(ink),
            0 if ink == 0 => {}
            alpha => {
                for one in part {
                    *one = ink + times(*one, 255 - alpha);
                }
            }
        }
        from += many;
    }
}

/// Between two colours, 0 to 256.
fn blend(a: u32, b: u32, share: u32) -> u32 {
    let low = ((a & 0x00ff_00ff) * (256 - share) + (b & 0x00ff_00ff) * share) >> 8 & 0x00ff_00ff;
    let high =
        (((a >> 8) & 0x00ff_00ff) * (256 - share) + ((b >> 8) & 0x00ff_00ff) * share) & 0xff00_ff00;
    low | high
}

/// Letters are mixed with what is below them by how bright it looks, as Windows does it.
struct Light {
    to: [f32; 256],
    from: Vec<u8>,
}

static LIGHT: LazyLock<Light> = LazyLock::new(|| {
    let gamma = text::smoothing().unwrap_or(text::PLAIN) as f32;
    Light {
        to: std::array::from_fn(|n| (n as f32 / 255.0).powf(gamma)),
        from: (0..=4096)
            .map(|n| ((n as f32 / 4096.0).powf(1.0 / gamma) * 255.0 + 0.5) as u8)
            .collect(),
    }
});

/// Ink on one pixel. `cover`: of its red, its green, its blue, and all of it.
fn lit(under: u32, colour: u32, cover: [u8; 4]) -> u32 {
    let [r, g, b, all] = cover;
    if r | g | b == 0 {
        return under;
    }
    if r & g & b == 255 && colour >> 24 == 255 {
        return colour;
    }
    if under >> 24 != 255 {
        return over(under, times(colour, all as u32));
    }
    let full = over(under, colour);
    let part = |shift: u32, cover: u8| {
        let light = |value: u32| LIGHT.to[(value >> shift & 255) as usize];
        let (a, b) = (light(under), light(full));
        (LIGHT.from[((a + (b - a) * cover as f32 / 255.0) * 4096.0 + 0.5) as usize] as u32) << shift
    };
    0xff00_0000 | part(16, r) | part(8, g) | part(0, b)
}

impl Painter<'_> {
    pub fn save(&mut self) {
        self.before.push(self.now.clone());
    }

    pub fn restore(&mut self) {
        if let Some(before) = self.before.pop() {
            self.now = before;
        }
    }

    pub fn opacity(&self) -> f64 {
        self.now.opacity
    }

    pub fn set_opacity(&mut self, value: f64) {
        self.now.opacity = value.clamp(0.0, 1.0);
    }

    pub fn shift(&mut self, by: Point) {
        self.now.way = self.now.way.shifted(by.x, by.y);
    }

    pub fn zoom(&mut self, x: f64, y: f64) {
        self.now.way = self.now.way.scaled(x, y);
    }

    /// In degrees, with the clock.
    pub fn turn(&mut self, degrees: f64) {
        self.now.way = self.now.way.turned(degrees);
    }

    /// How many pixels one step is.
    pub fn scale(&self) -> f64 {
        self.now.way.scale()
    }

    /// From here on only what lies in this shape is painted.
    pub fn clip(&mut self, path: &Path) {
        let mut shape = Shape::filled(path, self.now.way);
        let before = self.now.clip.clone();
        let now = shape.area().common(before.area);
        let mut mask = vec![0u8; (now.w * now.h) as usize];
        shape.sweep(now, |y, x, cover| {
            let from = ((y - now.y) * now.w + x - now.x) as usize;
            mask[from..from + cover.len()].copy_from_slice(cover);
            if let Some(old) = &before.mask {
                let there = ((y - before.area.y) * before.area.w + x - before.area.x) as usize;
                for (one, more) in mask[from..]
                    .iter_mut()
                    .zip(&old[there..there + cover.len()])
                {
                    *one = (*one as u32 * *more as u32 / 255) as u8;
                }
            }
        });
        self.now.clip = Clip {
            area: now,
            mask: Some(Rc::new(mask)),
        };
    }

    /// The same for a box, on whole pixels.
    pub fn clip_rect(&mut self, r: Rect) {
        let (a, b) = (
            self.now.way.of(at(r.x, r.y)),
            self.now.way.of(at(r.right(), r.bottom())),
        );
        let (left, top) = (nearest(a.x), nearest(a.y));
        let r = area(left, top, nearest(b.x) - left, nearest(b.y) - top);
        let before = self.now.clip.clone();
        let now = before.area.common(r);
        let mask = before.mask.map(|old| {
            Rc::new(
                (now.y..now.y + now.h)
                    .flat_map(|y| {
                        let from =
                            ((y - before.area.y) * before.area.w + now.x - before.area.x) as usize;
                        old[from..from + now.w as usize].iter().copied()
                    })
                    .collect::<Vec<u8>>(),
            )
        });
        self.now.clip = Clip { area: now, mask };
    }

    fn lay(&mut self, mut shape: Shape, ink: &Ink) {
        let clip = self.now.clip.clone();
        let (dots, wide) = (&mut *self.dots, self.wide);
        let within = match ink {
            Ink::Around(.., far) => clip.area.common(*far),
            _ => clip.area,
        };
        shape.sweep(within, |y, x, cover| {
            let from = (y * wide + x) as usize;
            let row = &mut dots[from..from + cover.len()];
            if clip.mask.is_none()
                && let Some(colour) = ink.even(y)
            {
                return even(row, cover, colour);
            }
            let mask = clip.mask.as_ref().map(|mask| {
                let from = ((y - clip.area.y) * clip.area.w + x - clip.area.x) as usize;
                &mask[from..from + cover.len()]
            });
            ink.row(y, x, cover.len(), |n, colour| {
                let mut share = cover[n] as u32;
                if let Some(mask) = mask {
                    share = share * mask[n] as u32 / 255;
                }
                match share {
                    0 => {}
                    255 => row[n] = over(row[n], colour),
                    _ => row[n] = over(row[n], times(colour, share)),
                }
            });
        });
    }

    pub fn fill(&mut self, path: &Path, brush: impl Into<Brush>) {
        let ink = Ink::of(&brush.into(), &self.now);
        self.lay(Shape::filled(path, self.now.way), &ink);
    }

    pub fn stroke(&mut self, path: &Path, pen: &Pen) {
        let ink = Ink::of(&pen.brush, &self.now);
        self.lay(
            Shape::stroked(path, self.now.way, pen.width, pen.round),
            &ink,
        );
    }

    pub fn fill_rect(&mut self, r: Rect, brush: impl Into<Brush>) {
        self.fill(&Path::rounded(r, 0.0), brush);
    }

    /// A box with soft corners.
    pub fn rounded(&mut self, r: Rect, radius: f64, brush: impl Into<Brush>) {
        if !r.empty() {
            self.fill(&Path::rounded(r, radius), brush);
        }
    }

    /// Only its edge.
    pub fn outline(&mut self, r: Rect, radius: f64, pen: &Pen) {
        if !r.empty() {
            self.stroke(&Path::rounded(r, radius), pen);
        }
    }

    pub fn disc(&mut self, centre: Point, rx: f64, ry: f64, brush: impl Into<Brush>) {
        if rx > 0.0 && ry > 0.0 {
            self.fill(&Path::ellipse(centre, rx, ry), brush);
        }
    }

    pub fn circle(&mut self, centre: Point, radius: f64, pen: &Pen) {
        self.stroke(&Path::ellipse(centre, radius, radius), pen);
    }

    /// A small picture, softly stretched.
    pub fn picture(&mut self, r: Rect, picture: &Picture) {
        let whole = (picture.wide * picture.high) as usize;
        if whole > 0 && picture.dots.len() >= whole && !r.empty() {
            let ink = Ink::Picture(
                picture,
                self.now.way.back(),
                r,
                (self.now.opacity * 256.0) as u32,
            );
            self.lay(Shape::filled(&Path::rounded(r, 0.0), self.now.way), &ink);
        }
    }

    /// Copy a finished picture over the whole ground, pixel by pixel. It has the size of the canvas, and replaces what is there.
    pub fn stamp(&mut self, picture: &Picture) {
        let clip = self
            .now
            .clip
            .area
            .common(area(0, 0, picture.wide as i32, picture.high as i32));
        for y in clip.y..clip.y + clip.h {
            let to = (y * self.wide + clip.x) as usize;
            let from = (y * picture.wide as i32 + clip.x) as usize;
            let many = clip.w as usize;
            self.dots[to..to + many].copy_from_slice(&picture.dots[from..from + many]);
        }
    }

    /// One line. `from`: where its base line begins.
    pub fn text(&mut self, from: Point, line: &str, font: &Font, brush: impl Into<Brush>) {
        let brush = brush.into();
        let made = text::shaped(font, line);
        let way = self.now.way;
        let [a, _, _, d, _, _] = way.0;
        // Qt keeps letters as pixels up to this size, and draws larger ones as shapes
        let large =
            !way.straight() || (font.size as f64 * font.size as f64 * a * d).abs() >= 4096.0;
        let ink = Ink::of(&brush, &self.now);
        // With a gradient, or less than all of the opacity, only the middle of the three shares counts, as in Qt
        let solid = matches!(ink, Ink::Plain(_)) && (self.now.opacity * 256.0) as u32 == 256;
        for run in &made.runs {
            if large {
                let start = run.x + if run.level % 2 == 1 { run.width } else { 0.0 };
                self.save();
                self.shift(at(from.x + start, from.y));
                self.lay(Shape::filled(&text::outline(run), self.now.way), &ink);
                self.restore();
                continue;
            }
            let back = run.level % 2 == 1;
            let mut x = run.x + if back { run.width } else { 0.0 };
            for (n, index) in run.glyphs.iter().enumerate() {
                let (advance, offset) = (run.advances[n] as f64, run.offsets[n]);
                if back {
                    x -= advance;
                }
                let along = offset.advanceOffset as f64;
                let spot = way.of(at(
                    from.x + x + if back { -along } else { along },
                    from.y - offset.ascenderOffset as f64,
                ));
                // On a 64th of a pixel, and from the one after it on a sixth
                let left = ((spot.x * 64.0).trunc() + 1.0) / 64.0;
                let sixth = match run.hinting {
                    Hinting::Full => 0,
                    _ => ((left - left.floor()) * 6.0).floor() as u8,
                };
                let (px, py) = (left.floor() as i32, nearest((spot.y * 64.0).trunc() / 64.0));
                if let Some(glyph) = text::glyph(run, *index, sixth, [a, d]) {
                    self.print(&glyph, px, py, &ink, solid);
                }
                if !back {
                    x += advance;
                }
            }
        }
    }

    fn print(&mut self, glyph: &text::Glyph, x: i32, y: i32, ink: &Ink, solid: bool) {
        let clip = self.now.clip.clone();
        let place = area(x + glyph.x, y + glyph.y, glyph.wide, glyph.high);
        let seen = place.common(clip.area);
        let opacity = (self.now.opacity * 255.0 + 0.5) as u32;
        for y in seen.y..seen.y + seen.h {
            let from = (y * self.wide + seen.x) as usize;
            let row = &mut self.dots[from..from + seen.w as usize];
            let there = ((y - place.y) * place.w + seen.x - place.x) as usize;
            let masked = |n: usize, share: u8| match &clip.mask {
                Some(mask) => {
                    let one =
                        mask[((y - clip.area.y) * clip.area.w + seen.x - clip.area.x) as usize + n];
                    (share as u32 * one as u32 / 255) as u8
                }
                None => share,
            };
            match &glyph.dots {
                Dots::Cover(cover) => ink.row(y, seen.x, seen.w as usize, |n, colour| {
                    let share = cover[there + n].map(|one| masked(n, one));
                    row[n] = if solid {
                        lit(row[n], colour, share)
                    } else {
                        over(row[n], times(colour, share[1] as u32))
                    };
                }),
                Dots::Coloured(dots) => {
                    for (n, one) in row.iter_mut().enumerate() {
                        *one = over(
                            *one,
                            times(dots[there + n], masked(n, opacity as u8) as u32),
                        );
                    }
                }
            }
        }
    }
}

/// Everything that a line of this width covers.
pub fn reach(path: &Path, width: f64) -> Rect {
    path.bounds().grown(width / 2.0 + 7.0) // with some air
}
