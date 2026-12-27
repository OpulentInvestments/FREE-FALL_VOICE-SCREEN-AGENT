//! Small grey pictures that only say whether something moved. They never leave this PC.

use crate::{
    capture,
    picture::{Box4, Filter, Grey},
    windows::{height, width},
};

/// How large they are.
pub const SMALL: (usize, usize) = (160, 100);

/// Of a part of the screen. Windows shrinks it on the way: that takes half of the time of a full picture, and it is needed several times for each
/// step. None when there is too little of it.
pub fn glance(part: Box4) -> Option<Grey> {
    let (wide, high) = (width(part), height(part));
    if wide < 20 || high < 20 {
        return None;
    }
    let size = (wide.min(4 * SMALL.0 as i32), high.min(4 * SMALL.1 as i32));
    match capture::shrunk(part, size.0, size.1) {
        Ok(small) => Some(small.grey().resize(SMALL.0, SMALL.1, Filter::Box)),
        Err(_) => slow(part),
    }
}

/// The same from a full picture.
pub fn slow(part: Box4) -> Option<Grey> {
    let whole = capture::bare(part).ok()?;
    Some(whole.grey().resize(SMALL.0, SMALL.1, Filter::Bicubic))
}

/// Whether two of them show something different. A blinking cursor is not enough. `skip`: parts that do not count, such as the button under the
/// pointer.
pub fn differs(a: Option<&Grey>, b: Option<&Grey>, skip: &[Box4]) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    if (a.wide, a.high) != (b.wide, b.high) {
        return false;
    }
    let mut gap = a.difference(b);
    for part in skip {
        gap.fill(*part, 0);
    }
    gap.above(11) > 6
}

/// Nothing is drawn yet below the bars of a browser.
pub fn empty(shot: &Grey) -> bool {
    let below = [0, 18, SMALL.0 as i32, SMALL.1 as i32];
    let (low, high) = shot.crop(below).extremes();
    high - low < 12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blinking_cursor_is_not_a_change() {
        let old = Grey::new(SMALL.0, SMALL.1);
        let mut new = old.clone();
        new.fill([10, 10, 10, 15], 200); // six dots, one below the other
        assert!(!differs(Some(&old), Some(&new), &[]));
        new.fill([10, 10, 11, 15], 200);
        assert!(differs(Some(&old), Some(&new), &[]));
        assert!(!differs(Some(&old), Some(&new), &[[8, 8, 12, 16]]));
        assert!(!differs(None, Some(&new), &[]));
        assert!(!differs(Some(&old), Some(&Grey::new(3, 3)), &[]));
        let mut faint = old.clone();
        faint.fill([0, 0, 80, 80], 11);
        assert!(!differs(Some(&old), Some(&faint), &[]));
        faint.fill([0, 0, 80, 80], 12);
        assert!(differs(Some(&old), Some(&faint), &[]));
    }

    #[test]
    fn a_page_without_anything_is_empty() {
        let mut shot = Grey::new(SMALL.0, SMALL.1);
        shot.fill([0, 0, 159, 17], 90); // the bars
        assert!(empty(&shot));
        shot.fill([20, 40, 60, 44], 12);
        assert!(!empty(&shot));
    }
}
