//! Pictures of the screen for the model and for comparisons. Password fields, windows that guard something and pages for signing in are black in
//! them. The windows of the desk are never in them: Windows leaves those out.

use crate::{
    Seen, Unseen,
    picture::{Box4, Picture},
    tree,
    windows::{self as wins, height, width},
};
use windows::Win32::Graphics::Gdi::*;
use xenode_mind::{
    rows::{Rect, Row},
    veil::Veil,
    window::Window,
};

/// A copy of a part of the screen, in another size when that is wanted. `quick`: Windows leaves dots out instead of mixing them.
fn copied(part: Box4, (to_wide, to_high): (i32, i32), quick: bool) -> Seen<Vec<u8>> {
    let (wide, high) = (width(part), height(part));
    if wide <= 0 || high <= 0 || to_wide <= 0 || to_high <= 0 {
        return Err(Unseen::new("no such part of the screen"));
    }
    let mut bytes = vec![0u8; to_wide as usize * to_high as usize * 4];
    // SAFETY: everything that is made here is released again, and Windows writes exactly as many bytes as there are.
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err(Unseen::new("no screen"));
        }
        let copy = CreateCompatibleDC(Some(screen));
        let dots = CreateCompatibleBitmap(screen, to_wide, to_high);
        let before = SelectObject(copy, dots.into());
        let done = if quick {
            SetStretchBltMode(copy, COLORONCOLOR);
            StretchBlt(
                copy,
                0,
                0,
                to_wide,
                to_high,
                Some(screen),
                part[0],
                part[1],
                wide,
                high,
                SRCCOPY,
            )
            .as_bool()
        } else {
            BitBlt(
                copy,
                0,
                0,
                wide,
                high,
                Some(screen),
                part[0],
                part[1],
                SRCCOPY | CAPTUREBLT,
            )
            .is_ok()
        };
        SelectObject(copy, before);
        let mut head = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: to_wide,
                biHeight: -to_high,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = GetDIBits(
            copy,
            dots,
            0,
            to_high as u32,
            Some(bytes.as_mut_ptr().cast()),
            &mut head,
            DIB_RGB_COLORS,
        );
        _ = DeleteObject(dots.into());
        _ = DeleteDC(copy);
        ReleaseDC(None, screen);
        if !done || lines != to_high {
            return Err(Unseen::new("the screen could not be copied"));
        }
    }
    Ok(bytes)
}

/// The screen as it is, with everything on it. Only for comparisons on this PC.
pub fn bare(part: Box4) -> Seen<Picture> {
    let bytes = copied(part, (width(part), height(part)), false)?;
    Ok(Picture::from_windows(
        width(part) as usize,
        height(part) as usize,
        &bytes,
    ))
}

/// A part of the screen, made smaller by Windows while it is copied: the quick way, which leaves dots out.
pub fn shrunk(part: Box4, wide: i32, high: i32) -> Seen<Picture> {
    let bytes = copied(part, (wide, high), true)?;
    Ok(Picture::from_windows(wide as usize, high as usize, &bytes))
}

pub fn meet(a: Box4, b: Box4) -> bool {
    a[0].max(b[0]) < a[2].min(b[2]) && a[1].max(b[1]) < a[3].min(b[3])
}

/// What of a box is not covered by the others, as boxes of left, top, width and height.
pub fn visible_parts(rect: Box4, covers: &[Box4]) -> Vec<Rect> {
    let mut parts = vec![rect];
    for cover in covers {
        let mut left = Vec::new();
        for part in parts {
            if !meet(part, *cover) {
                left.push(part);
                continue;
            }
            let ([a, b, c, d], [x, y, r, s]) = (part, *cover);
            left.extend([
                [a, b, c, d.min(y)],
                [a, b.max(s), c, d],
                [a, b.max(y), c.min(x), d.min(s)],
                [a.max(r), b.max(y), c, d.min(s)],
            ]);
        }
        parts = left
            .into_iter()
            .filter(|p| p[2] > p[0] && p[3] > p[1])
            .collect();
    }
    parts
        .into_iter()
        .map(|[a, b, c, d]| [a, b, c - a, d - b])
        .collect()
}

/// The class of the windows that float over everything, as `xenode-float` calls it.
pub const OURS: &str = "XenodeFloat";

/// Takes pictures, and knows afterwards what was black in the last one.
#[derive(Clone, Debug, Default)]
pub struct Capture {
    /// The process of the desk. Its windows are left out by Windows itself.
    pub own: u32,
    /// A page for signing in may be in it. Its password fields are black as everywhere.
    pub sign_in: bool,
    /// What the user has read out for a field. It is black as well, also where everybody can read it.
    pub veil: Veil,
    pub covered: Vec<Rect>,
}

/// What a picture has to know about the screen. Windows tells it, and in a test somebody else does.
pub trait Scene {
    /// Windows itself asks for something, and nobody may look.
    fn shut_out(&self) -> bool;
    fn dots(&self, part: Box4) -> Seen<Picture>;
    /// Every window that is to be seen, the one in front first.
    fn windows(&self) -> Vec<Window>;
    /// It guards passwords or the safety of this PC.
    fn guarded(&self, win: &Window) -> bool;
    /// Where its password fields are.
    fn masks(&self, win: &Window) -> Seen<Vec<Rect>>;
    /// Everything that it tells.
    fn rows(&self, win: &Window) -> Seen<Vec<Row>>;
}

/// The screen of this PC.
pub struct Real;

impl Scene for Real {
    fn shut_out(&self) -> bool {
        wins::shut_out()
    }

    fn dots(&self, part: Box4) -> Seen<Picture> {
        bare(part)
    }

    fn windows(&self) -> Vec<Window> {
        let mut all = wins::top_windows();
        if let Some(front) = wins::foreground()
            && all.iter().all(|one| one.hwnd != front.hwnd)
        {
            all.insert(0, front);
        }
        all.retain(|one| !wins::minimised(one.hwnd));
        all
    }

    fn guarded(&self, win: &Window) -> bool {
        wins::protected_reason(Some(win)).is_some()
    }

    fn masks(&self, win: &Window) -> Seen<Vec<Rect>> {
        tree::masks(win)
    }

    fn rows(&self, win: &Window) -> Seen<Vec<Row>> {
        tree::on_screen(win, true)
    }
}

impl Capture {
    pub fn new(own: u32) -> Capture {
        Capture {
            own,
            ..Capture::default()
        }
    }

    pub fn image(&mut self, region: Box4) -> Seen<Picture> {
        self.image_of(&Real, region)
    }

    /// The picture, with everything in black that nobody may see. No picture at all when that cannot be told.
    pub fn image_of(&mut self, scene: &dyn Scene, region: Box4) -> Seen<Picture> {
        if scene.shut_out() {
            return Err(Unseen::new("Secure desktop"));
        }
        let mut image = scene.dots(region)?;
        self.covered = self.covers(scene, region);
        let [left, top, ..] = region;
        for [x, y, w, h] in &self.covered {
            let part = [x - left - 4, y - top - 4, x - left + w + 4, y - top + h + 4];
            image.fill(part, [0; 3]);
        }
        Ok(image)
    }

    /// The places that have to be black.
    fn covers(&self, scene: &dyn Scene, region: Box4) -> Vec<Rect> {
        let (mut fields, mut over): (Vec<Rect>, Vec<Box4>) = (Vec::new(), Vec::new());
        for one in scene.windows() {
            let [x, y, r, b] = one.rect;
            let hidden = |o: &Box4| o[0] <= x && o[1] <= y && o[2] >= r && o[3] >= b;
            if !meet(region, one.rect)
                || self.own != 0 && one.pid == self.own
                || over.iter().any(hidden)
            {
                continue;
            }
            if wins::asks_to_sign_in(&one.title) && !self.sign_in || scene.guarded(&one) {
                fields.extend(visible_parts(one.rect, &over));
                continue;
            }
            match self.private(scene, &one) {
                Ok(some) => {
                    fields.extend(some);
                    // Our own windows are mostly clear, and what lies under them is in the picture
                    if one.cls != OURS {
                        over.push(one.rect);
                    }
                }
                // Whoever does not say where its passwords stand is not shown at all
                Err(_) => fields.extend(visible_parts(one.rect, &over)),
            }
        }
        fields
    }

    /// The password fields of a window, and all that shows what was read out for one.
    fn private(&self, scene: &dyn Scene, win: &Window) -> Seen<Vec<Rect>> {
        let mut fields = scene.masks(win)?;
        if !self.veil.is_empty() {
            let tells = |row: &Row| self.veil.covers(&row.title) || self.veil.covers(row.value());
            let rows = scene.rows(win)?;
            fields.extend(rows.iter().filter(|row| tells(row)).map(|row| row.rect));
        }
        Ok(fields)
    }

    /// Nothing there was black in the last picture.
    pub fn safe_point(&self, x: i32, y: i32) -> bool {
        !self
            .covered
            .iter()
            .any(|[l, t, w, h]| l - 4 <= x && x <= l + w + 4 && t - 4 <= y && y <= t + h + 4)
    }
}
