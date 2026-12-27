//! A line of text that is typed in, inside a box: where its letters are, how far it is pushed to the left, and how it looks.

use crate::entry::Entry;
use xenode_glass::{
    Colour, Point, Rect, at,
    paint::Painter,
    rect,
    text::{self, Font},
};

#[derive(Clone, Debug)]
pub struct Look {
    pub font: Font,
    pub ink: Colour,
    /// For the words that say what could stand there.
    pub quiet: Colour,
    /// What is chosen.
    pub chosen: Colour,
    pub chosen_ink: Colour,
    /// Only dots are shown.
    pub secret: bool,
}

/// What is shown of a text: dots for a secret.
fn shown(entry: &Entry, secret: bool) -> String {
    let text = entry.shown();
    if secret {
        "●".repeat(text.chars().count())
    } else {
        text
    }
}

/// From a byte of the text to one of what is shown.
fn moved(entry: &Entry, byte: usize, secret: bool) -> usize {
    if secret {
        entry.shown()[..byte].chars().count() * '●'.len_utf8()
    } else {
        byte
    }
}

/// How far a byte is from the beginning of the line.
fn place(stops: &[(usize, f64)], byte: usize) -> f64 {
    stops
        .iter()
        .rev()
        .find(|one| one.0 <= byte)
        .map_or(0.0, |one| one.1)
}

/// The box of the line in `r`, and where its base line is.
fn within(r: Rect, font: &Font) -> (Rect, f64) {
    let m = font.metrics();
    let high = m.ascent.round() + m.descent.round();
    let top = r.y + ((r.h - high + 1.0) / 2.0).trunc();
    (rect(r.x + 2.0, top, r.w - 4.0, high), top + m.ascent)
}

/// How far the text has to be pushed to the left, so that the caret can be seen. `now`: how far it is.
pub fn follow(r: Rect, entry: &Entry, now: i32, look: &Look) -> i32 {
    let room = within(r, &look.font).0.w as i32;
    let text = shown(entry, look.secret);
    let made = text::shaped(&look.font, &text);
    let caret = place(&made.stops(&text), moved(entry, entry.caret(), look.secret)).round() as i32;
    let used = made.width.round() as i32 + 1;
    if used <= room {
        0
    } else if caret - now >= room {
        caret - room + 1
    } else if caret - now < 0 && now < used {
        caret
    } else if used - now < room {
        used - room + 1
    } else {
        now.max(0)
    }
}

/// The byte of what is shown in the entry that lies at this place.
pub fn byte_at(r: Rect, entry: &Entry, scroll: i32, look: &Look, x: f64) -> usize {
    let x = x - within(r, &look.font).0.x + scroll as f64;
    let text = shown(entry, look.secret);
    let byte = text::shaped(&look.font, &text)
        .stops(&text)
        .into_iter()
        .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
        .map_or(0, |one| one.0);
    if look.secret {
        let letters = byte / '●'.len_utf8();
        let all = entry.shown();
        all.char_indices()
            .nth(letters)
            .map_or(all.len(), |one| one.0)
    } else {
        byte
    }
}

/// Where the caret is, and how high.
pub fn caret(r: Rect, entry: &Entry, scroll: i32, look: &Look) -> (Point, f64) {
    let line = within(r, &look.font).0;
    let text = shown(entry, look.secret);
    let stops = text::shaped(&look.font, &text).stops(&text);
    let x = place(&stops, moved(entry, entry.caret(), look.secret));
    (at(line.x + x - scroll as f64, line.y), line.h)
}

/// `hint`: what stands there as long as nothing is typed. `caret`: it can be seen at the moment.
pub fn draw(
    p: &mut Painter,
    r: Rect,
    entry: &Entry,
    scroll: i32,
    look: &Look,
    hint: &str,
    caret: bool,
) {
    let (font, (line, base)) = (&look.font, within(r, &look.font));
    p.save();
    p.clip_rect(r);
    if entry.empty() {
        let m = font.metrics();
        let top = line.y + (line.h - m.height()) / 2.0;
        p.text(
            at(line.x, top + m.ascent),
            &font.elided(hint, line.w),
            font,
            look.quiet,
        );
    }
    let text = shown(entry, look.secret);
    let left = line.x - scroll as f64;
    let stops = text::shaped(font, &text).stops(&text);
    let spot = |byte: usize| place(&stops, moved(entry, byte, look.secret));
    p.text(at(left, base), &text, font, look.ink);
    if let Some((from, to)) = entry.choice() {
        let (a, b) = (spot(from), spot(to));
        let chosen = rect(left + a.min(b), line.y, (b - a).abs(), line.h);
        p.fill_rect(chosen, look.chosen);
        p.save();
        p.clip_rect(chosen);
        p.text(at(left, base), &text, font, look.chosen_ink);
        p.restore();
    }
    if !entry.open.is_empty() {
        // Letters that are not finished have a line below them
        let to = entry.caret();
        let (a, b) = (spot(to - entry.open.len()), spot(to));
        p.fill_rect(
            rect(left + a.min(b), (base + 2.0).round(), (b - a).abs(), 1.0),
            look.ink,
        );
    }
    if caret {
        p.fill_rect(
            rect(left + spot(entry.caret()), line.y, 1.0, line.h),
            look.ink,
        );
    }
    p.restore();
}
