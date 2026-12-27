//! Colours, and what one calls them.

use crate::dots::{Mask, View, apart, hsv};
use std::fmt;
use xenode_py::Str;

const HUES: [(f64, &str); 9] = [
    (14.0, "red"),
    (42.0, "orange"),
    (70.0, "yellow"),
    (165.0, "green"),
    (195.0, "cyan"),
    (255.0, "blue"),
    (290.0, "purple"),
    (345.0, "pink"),
    (361.0, "red"),
];

/// The other names of a colour.
fn plain(name: &str) -> &str {
    match name {
        "grey" | "silver" => "gray",
        "violet" | "lila" | "indigo" => "purple",
        "magenta" | "rose" => "pink",
        "turquoise" | "teal" | "aqua" => "cyan",
        "lime" | "olive" | "mint" => "green",
        "navy" => "blue",
        "gold" => "yellow",
        "beige" => "white",
        "crimson" | "scarlet" | "maroon" => "red",
        "amber" => "orange",
        name => name,
    }
}

/// Red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Color(pub [u8; 3]);

/// Hue (0 to 360), how full a colour is, and how light (0 to 1).
fn seen_as([r, g, b]: [u8; 3]) -> (f64, f64, f64) {
    let [r, g, b] = [r, g, b].map(|one| one as f64 / 255.0);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let far = high - low;
    let hue = if far == 0.0 {
        0.0
    } else {
        60.0 * if high == r {
            ((g - b) / far).rem_euclid(6.0)
        } else if high == g {
            (b - r) / far + 2.0
        } else {
            (r - g) / far + 4.0
        }
    };
    (hue, if high > 0.0 { far / high } else { 0.0 }, high)
}

fn hue_name(hue: f64) -> &'static str {
    HUES.iter()
        .find(|(end, _)| hue < *end)
        .map_or("red", |one| one.1)
}

/// (red, green, blue) of "#2b87d1", or None when it is a name.
pub fn parsed(text: &str) -> Option<[u8; 3]> {
    let text = text.bare().low();
    let text = text.trim_start_matches('#');
    if ![3, 6].contains(&text.size()) || !text.chars().all(|c| "0123456789abcdef".contains(c)) {
        return None;
    }
    let digit = |n: usize| (text.as_bytes()[n] as char).to_digit(16).unwrap_or(0) as u8;
    Some(std::array::from_fn(|n| {
        if text.len() == 3 {
            digit(n) * 17
        } else {
            digit(2 * n) * 16 + digit(2 * n + 1)
        }
    }))
}

impl Color {
    /// From blue, green and red.
    pub fn of([b, g, r]: [u8; 3]) -> Color {
        Color([r, g, b])
    }

    /// What one calls this colour, the best name first. At a border between two both are right.
    pub fn names(self) -> Vec<&'static str> {
        const NEAR: f64 = 7.0;
        let (hue, full, light) = seen_as(self.0);
        if light < 0.18 {
            let grey = light > 0.13 && full < 0.3;
            return if grey {
                vec!["black", "gray"]
            } else {
                vec!["black"]
            };
        }
        if full < 0.16 || full < 0.24 && light < 0.35 {
            let white = light > 0.86;
            let mut first = vec![if white { "white" } else { "gray" }];
            if 0.8 < light && light <= 0.92 && white {
                first.push("gray");
            } else if 0.78 < light && light <= 0.86 {
                first.push("white");
            } else if light < 0.24 {
                first.push("black");
            }
            if full > 0.1 {
                first.push(hue_name(hue));
            }
            return first;
        }
        let mut out: Vec<&str> = vec![];
        for at in [hue, hue - NEAR, hue + NEAR] {
            let name = hue_name(at.rem_euclid(360.0));
            if !out.contains(&name) {
                out.push(name);
            }
        }
        let has = |out: &[&str], name: &str| out.contains(&name);
        if has(&out, "orange") && light < 0.68
            || ["red", "yellow"].contains(&out[0]) && 0.25 < light && light < 0.5 && full < 0.75
        {
            if out[0] == "orange" {
                out.insert(0, "brown");
            } else {
                out.push("brown");
            }
        }
        if ["red", "pink", "purple"].contains(&out[0])
            && full < 0.5
            && light > 0.7
            && !has(&out, "pink")
        {
            out.push("pink");
        }
        if out[0] == "pink" && hue < 325.0 && !has(&out, "purple") {
            // Magenta: a dark one is called purple
            out.insert(usize::from(light > 0.68), "purple");
        }
        if full < 0.24 {
            out.push("gray");
            if light > 0.9 {
                out.push("white");
            }
        }
        out
    }

    pub fn name(self) -> &'static str {
        self.names()[0]
    }

    /// Whether one can call this colour that: "green", "dark blue", "#2b87d1".
    pub fn is(self, text: &str) -> bool {
        if text.starts_with('#')
            && let Some(exact) = parsed(text)
        {
            return (0..3).all(|n| self.0[n].abs_diff(exact[n]) <= 32);
        }
        let text = text.low().replace('-', " ");
        let words = text.words();
        let Some(last) = words.last() else {
            return false;
        };
        if !self.names().contains(&plain(last)) {
            return false;
        }
        let (_, full, light) = seen_as(self.0);
        let has = |word: &str| words.contains(&word);
        !(has("dark") && light > 0.7
            || (has("light") || has("pale")) && (light < 0.6 || full > 0.75))
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "{} #{r:02x}{g:02x}{b:02x}", self.name())
    }
}

/// A colour as a program says it.
#[derive(Clone, Debug, PartialEq)]
pub enum Wanted {
    Name(String),
    /// Red, green and blue.
    Exact([u8; 3]),
}

impl Wanted {
    pub fn of(text: &str) -> Wanted {
        match parsed(text).filter(|_| text.starts_with('#')) {
            Some(exact) => Wanted::Exact(exact),
            None => Wanted::Name(text.to_owned()),
        }
    }
}

/// Where a picture has this colour. An error when nobody knows it.
pub fn only(px: View, colour: &Wanted) -> Result<Mask, String> {
    let said = match colour {
        Wanted::Exact([r, g, b]) => return Ok(apart(px, [*b, *g, *r], 32).turned()),
        Wanted::Name(said) => said,
    };
    let text = said.low().replace('-', " ");
    let words = text.words();
    let name = words.last().map_or("", |word| plain(word));
    let has = |word: &str| words.contains(&word);
    let light = if has("dark") {
        (0.18, 0.7)
    } else if has("light") || has("pale") {
        (0.6, 1.0)
    } else {
        (0.18, 1.0)
    };
    let part = |one: f64| (one * 255.0).round_ties_even() as u8;
    // (lowest and highest hue, how full, how light)
    type Those = ((i32, i32), (f64, f64), (f64, f64));
    let limits = |((from, to), full, light): Those| {
        (
            [(from / 2) as u8, part(full.0), part(light.0)],
            [(to / 2).min(179) as u8, part(full.1), part(light.1)],
        )
    };
    let those: Vec<Those> = match name {
        "white" => vec![((0, 360), (0.0, 0.16), (0.84, 1.0))],
        "gray" => vec![((0, 360), (0.0, 0.2), (0.18, 0.86))],
        "black" => vec![((0, 360), (0.0, 1.0), (0.0, 0.18))],
        "brown" => vec![((8, 46), (0.24, 1.0), (0.18, 0.68))],
        name => {
            let mut first = 0;
            let mut out = vec![];
            for (end, one) in HUES {
                let end = end as i32;
                if one == name {
                    out.push((((first - 5).max(0), end + 5), (0.2, 1.0), light));
                }
                first = end;
            }
            out
        }
    };
    if those.is_empty() {
        return Err(format!(
            "the colour {said} is not known. Take red, orange, yellow, green, cyan, blue, purple, pink, brown, white, gray, black, or #2b87d1"
        ));
    }
    let those: Vec<_> = those.into_iter().map(limits).collect();
    let mut out = Mask::new(px.wide, px.high);
    for (y, line) in px.lines().enumerate() {
        // The same colour comes many times in a row
        let mut last = (None, false);
        for (x, dot) in line.iter().enumerate() {
            let dot = [dot[0], dot[1], dot[2], 0];
            if last.0 != Some(dot) {
                let is = hsv(dot);
                let fits = |(low, high): &([u8; 3], [u8; 3])| {
                    (0..3).all(|n| low[n] <= is[n] && is[n] <= high[n])
                };
                last = (Some(dot), those.iter().any(fits));
            }
            if last.1 {
                out.set(x, y);
            }
        }
    }
    Ok(out)
}
