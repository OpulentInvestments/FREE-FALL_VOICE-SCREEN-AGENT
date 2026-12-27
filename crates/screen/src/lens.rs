//! One look after the other at the same part of the screen, with every picture that the monitor shows. Windows gives out one for each of them, so
//! there is no use in asking more often. These pictures never leave this PC.

use crate::{
    Seen, Unseen,
    dots::{Dot, View},
    picture::Box4,
};
use std::{ffi::c_void, rc::Rc, slice};
use windows::Win32::Graphics::Gdi::*;

/// One picture. As long as somebody has it, nothing is written over it.
pub struct Frame {
    pub wide: usize,
    pub high: usize,
    dots: Room,
}

/// Where the dots of a picture lie.
enum Room {
    Own(Vec<Dot>),
    Windows(Copy),
}

/// A picture that Windows itself writes into.
struct Copy {
    dc: HDC,
    map: HBITMAP,
    before: HGDIOBJ,
    dots: *mut Dot,
}

impl Frame {
    pub fn new(wide: usize, high: usize, dots: Vec<Dot>) -> Frame {
        assert_eq!(
            dots.len(),
            wide * high,
            "a picture has a dot for each place"
        );
        Frame {
            wide,
            high,
            dots: Room::Own(dots),
        }
    }

    pub fn dots(&self) -> &[Dot] {
        match &self.dots {
            Room::Own(dots) => dots,
            // SAFETY: Windows has made room for exactly so many dots, and it stays there until this is dropped. It is only written to while nobody
            // else has this picture, see `grab`.
            Room::Windows(copy) => unsafe {
                slice::from_raw_parts(copy.dots, self.wide * self.high)
            },
        }
    }

    pub fn view(&self) -> View<'_> {
        View::new(self.dots(), self.wide, self.high)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        // SAFETY: all three were made in `room` and are used nowhere else.
        unsafe {
            SelectObject(self.dc, self.before);
            _ = DeleteObject(self.map.into());
            _ = DeleteDC(self.dc);
        }
    }
}

/// Looks at one part of the screen again and again.
pub trait Lens {
    /// The next picture.
    fn grab(&mut self) -> Seen<Rc<Frame>>;
}

/// The screen of this PC.
pub struct Real {
    screen: HDC,
    part: Box4,
    ring: Vec<Rc<Frame>>,
}

impl Real {
    pub fn new(part: Box4) -> Seen<Real> {
        if part[2] <= part[0] || part[3] <= part[1] {
            return Err(Unseen::new("no such part of the screen"));
        }
        // SAFETY: it is given back when this is dropped.
        let screen = unsafe { GetDC(None) };
        if screen.is_invalid() {
            return Err(Unseen::new("no screen"));
        }
        Ok(Real {
            screen,
            part,
            ring: vec![],
        })
    }

    /// Room for one more picture.
    fn room(&self) -> Seen<Frame> {
        let [l, t, r, b] = self.part;
        let (wide, high) = (r - l, b - t);
        let head = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: wide,
                biHeight: -high,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut dots: *mut c_void = std::ptr::null_mut();
        // SAFETY: what is made here is released by `Copy`, or at once when the other half of it fails.
        unsafe {
            let dc = CreateCompatibleDC(Some(self.screen));
            let map =
                CreateDIBSection(Some(self.screen), &head, DIB_RGB_COLORS, &mut dots, None, 0);
            match map {
                Ok(map) if !dc.is_invalid() && !dots.is_null() => {
                    let before = SelectObject(dc, map.into());
                    Ok(Frame {
                        wide: wide as usize,
                        high: high as usize,
                        dots: Room::Windows(Copy {
                            dc,
                            map,
                            before,
                            dots: dots.cast(),
                        }),
                    })
                }
                made => {
                    if let Ok(map) = made {
                        _ = DeleteObject(map.into());
                    }
                    _ = DeleteDC(dc);
                    Err(Unseen::new("no room for a copy of the screen"))
                }
            }
        }
    }
}

impl Lens for Real {
    fn grab(&mut self) -> Seen<Rc<Frame>> {
        // One that nobody has any more is written over
        let free = self.ring.iter().position(|one| Rc::strong_count(one) == 1);
        let n = match free {
            Some(n) => n,
            None => {
                self.ring.push(Rc::new(self.room()?));
                self.ring.len() - 1
            }
        };
        let frame = &self.ring[n];
        let Room::Windows(copy) = &frame.dots else {
            return Err(Unseen::new("no room for a copy of the screen"));
        };
        // SAFETY: the copy is as large as the part, and nobody looks at it now.
        unsafe {
            BitBlt(
                copy.dc,
                0,
                0,
                frame.wide as i32,
                frame.high as i32,
                Some(self.screen),
                self.part[0],
                self.part[1],
                SRCCOPY,
            )
            .map_err(|_| Unseen::new("the screen could not be copied"))?;
            _ = GdiFlush();
        }
        Ok(frame.clone())
    }
}

impl Drop for Real {
    fn drop(&mut self) {
        self.ring.clear();
        // SAFETY: it came from GetDC, and nothing uses it any more.
        unsafe {
            ReleaseDC(None, self.screen);
        }
    }
}
