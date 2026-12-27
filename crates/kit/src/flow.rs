//! Text on several lines, broken where Qt breaks it.

use unicode_linebreak::{BreakOpportunity, linebreaks};
use xenode_glass::text::Font;

/// From one line to the next, more than the typeface has by itself.
const AIRY: f64 = 1.2;

pub struct Flow {
    /// Each line, and where it begins.
    pub lines: Vec<(String, f64)>,
    pub high: f64,
    pub wide: f64,
}

/// The lines of a text that may be so wide.
pub fn flow(text: &str, font: &Font, wide: f64) -> Flow {
    let high = font.metrics().height();
    let step = high * AIRY;
    let room = wide.max(20.0);
    let mut made = Flow {
        lines: Vec::new(),
        high: 0.0,
        wide: 0.0,
    };
    let mut y = 0.0;
    for part in text.split('\n') {
        let mut from = 0;
        let mut end = 0; // as far as it fits
        for (at, kind) in linebreaks(part) {
            if kind == BreakOpportunity::Mandatory && at < part.len() {
                continue;
            }
            // Blanks at the end of a line do not count
            if end > from && font.advance(part[from..at].trim_end()) > room {
                made.lines.push((part[from..end].trim_end().to_owned(), y));
                y += step;
                from = end;
            }
            end = at;
        }
        made.lines.push((part[from..].trim_end().to_owned(), y));
        y += step;
    }
    made.wide = made
        .lines
        .iter()
        .map(|one| font.advance(&one.0))
        .fold(0.0, f64::max);
    made.high = (y - step + high).max(0.0);
    made
}
