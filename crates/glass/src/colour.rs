//! Colours: made from names, mixed, lighter and darker, with the numbers that Qt gives.

use crate::tables::{NAMED, SVG};
use xenode_py::text::Str;

/// Each part has 16 bits, as in Qt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Colour {
    pub r: u16,
    pub g: u16,
    pub b: u16,
    pub a: u16,
}

pub const WHITE: Colour = rgb(255, 255, 255);
pub const BLACK: Colour = rgb(0, 0, 0);

pub const fn rgb(r: u8, g: u8, b: u8) -> Colour {
    rgba(r, g, b, 255)
}

pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Colour {
    Colour {
        r: r as u16 * 257,
        g: g as u16 * 257,
        b: b as u16 * 257,
        a: a as u16 * 257,
    }
}

fn part(value: f64) -> u16 {
    (value.clamp(0.0, 1.0) * 65535.0).round() as u16
}

impl Colour {
    pub fn of(r: f64, g: f64, b: f64, a: f64) -> Colour {
        Colour {
            r: part(r),
            g: part(g),
            b: part(b),
            a: part(a),
        }
    }

    /// The four parts, 0 to 1.
    pub fn parts(self) -> [f64; 4] {
        [self.r, self.g, self.b, self.a].map(|one| one as f64 / 65535.0)
    }

    pub fn bytes(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a].map(|one| (one >> 8) as u8)
    }

    /// The same colour, so solid: 0 to 1.
    pub fn solid(self, alpha: f64) -> Colour {
        Colour {
            a: part(alpha),
            ..self
        }
    }

    pub fn alpha(self) -> f64 {
        self.a as f64 / 65535.0
    }

    /// `#rrggbb`
    pub fn name(self) -> String {
        let [r, g, b, _] = self.bytes();
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// `#rrggbb` or a name that everybody knows. None for everything else.
    pub fn read(name: &str) -> Option<Colour> {
        let name = name.trim();
        if let Some(digits) = name.strip_prefix('#') {
            if !digits.is_ascii() || !digits.bytes().all(|one| one.is_ascii_hexdigit()) {
                return None;
            }
            let long = digits.len();
            let take = |n: usize, many: usize| {
                u32::from_str_radix(&digits[n * many..(n + 1) * many], 16).unwrap_or(0)
            };
            let one = |value: u32, many: usize| match many {
                1 => (value * 0x1111) as u16,
                2 => (value * 257) as u16,
                3 => ((value << 4) | (value >> 8)) as u16,
                _ => value as u16,
            };
            return match long {
                3 | 6 | 9 | 12 => {
                    let many = long / 3;
                    Some(Colour {
                        r: one(take(0, many), many),
                        g: one(take(1, many), many),
                        b: one(take(2, many), many),
                        a: 65535,
                    })
                }
                8 => Some(Colour {
                    a: one(take(0, 2), 2),
                    r: one(take(1, 2), 2),
                    g: one(take(2, 2), 2),
                    b: one(take(3, 2), 2),
                }),
                _ => None,
            };
        }
        let plain: String = name
            .chars()
            .filter(|one| *one != ' ')
            .flat_map(char::to_lowercase)
            .collect();
        if plain == "transparent" {
            return Some(rgba(0, 0, 0, 0));
        }
        SVG.iter()
            .find(|(known, _)| *known == plain)
            .map(|(_, value)| rgb((value >> 16) as u8, (value >> 8) as u8, *value as u8))
    }

    fn hue(self) -> (f64, u32, u32) {
        let (r, g, b) = (
            self.r as f64 / 65535.0,
            self.g as f64 / 65535.0,
            self.b as f64 / 65535.0,
        );
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let delta = most - least;
        let value = (most * 65535.0).round() as u32;
        if delta.abs() < 1e-9 {
            return (-1.0, 0, value);
        }
        let strong = (delta / most * 65535.0).round() as u32;
        let hue = if (r - most).abs() < 1e-9 {
            (g - b) / delta
        } else if (g - most).abs() < 1e-9 {
            2.0 + (b - r) / delta
        } else {
            4.0 + (r - g) / delta
        } * 60.0;
        (
            (if hue < 0.0 { hue + 360.0 } else { hue } * 100.0).round(),
            strong,
            value,
        )
    }

    fn hued(self, hue: f64, strong: u32, value: u32) -> Colour {
        let v = value as f64 / 65535.0;
        if strong == 0 || hue < 0.0 {
            return Colour::of(v, v, v, self.alpha());
        }
        let h = if hue >= 36000.0 { 0.0 } else { hue / 6000.0 };
        let s = strong as f64 / 65535.0;
        let step = h as i32;
        let f = h - step as f64;
        let p = v * (1.0 - s);
        let (q, t) = (v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
        let (r, g, b) = match step {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        Colour::of(r, g, b, self.alpha())
    }

    /// 116: by 16 percent.
    pub fn lighter(self, factor: u32) -> Colour {
        let (hue, mut strong, value) = self.hue();
        let mut value = factor * value / 100;
        if value > 65535 {
            strong = strong.saturating_sub(value - 65535);
            value = 65535;
        }
        self.hued(hue, strong, value)
    }

    pub fn darker(self, factor: u32) -> Colour {
        let (hue, strong, value) = self.hue();
        self.hued(hue, strong, value * 100 / factor)
    }
}

/// A colour of the tables. They are all right, a test sees that.
pub fn hex(name: &str) -> Colour {
    Colour::read(name).unwrap_or(BLACK)
}

/// A colour by its name or as #rrggbb.
pub fn colour(name: &str, otherwise: &str) -> Colour {
    let name = name.bare().casefold();
    let known = NAMED
        .iter()
        .find(|(known, _)| *known == name)
        .map_or(name.as_str(), |(_, value)| value);
    Colour::read(known).unwrap_or_else(|| hex(otherwise))
}

/// The colour between two others.
pub fn between(a: Colour, b: Colour, share: f64) -> Colour {
    let (a, b) = (a.parts(), b.parts());
    let mix = |n: usize| (a[n] + (b[n] - a[n]) * share).clamp(0.0, 1.0);
    Colour::of(mix(0), mix(1), mix(2), mix(3))
}
