//! Shapes and letters as the lines of a pen, for drawing in any program with a sheet: Paint, a whiteboard, a photo editor. Everything becomes a
//! path that the pointer follows with the button down. So nothing depends on the shape tools of a program, whose last shape stays selected and
//! is moved by the next drag, nor on its text boxes.
//!
//! The letters are single lines, drawn on a grid: 0 is the top of a capital letter and 10 the line it stands on. Small letters are small
//! capitals.

use xenode_py::text::{Kind, Str};

pub type Point = (f64, f64);
pub type Line = Vec<Point>;

/// Pixels in a second. Quicker, and a paint program sees corners where a curve was.
const SPEED: f64 = 1700.0;
/// Between two letters, between two words, from one line to the next: in the units of the grid.
const APART: f64 = 2.4;
const BLANK: f64 = 4.0;
const LINES: f64 = 17.0;
/// Of a capital letter.
const SMALL: f64 = 0.74;

/// Points along an oval, in degrees: 0 is at the right, 90 below, as on a screen.
pub fn arc(x: f64, y: f64, wide: f64, high: f64, begin: f64, end: f64, every: f64) -> Line {
    let count = ((end - begin).abs() / every).ceil().max(3.0) as usize;
    (0..=count)
        .map(|n| {
            let at = (begin + (end - begin) * n as f64 / count as f64).to_radians();
            (x + wide * at.cos(), y + high * at.sin())
        })
        .collect()
}

/// One part of a line: some points, or an arc of (x, y, half its width, half its height, from, to, degrees for each step).
enum Part {
    At(&'static [Point]),
    Arc([f64; 7]),
}
use Part::{Arc, At};

type Letter = (f64, &'static [&'static [Part]]);

const O: &[Part] = &[Arc([3.8, 5., 3.8, 5., -90., 270., 9.])];
const P: &[Part] = &[
    At(&[(0., 10.), (0., 0.), (3.2, 0.)]),
    Arc([3.2, 2.6, 2.7, 2.6, -90., 90., 9.]),
    At(&[(0., 5.2)]),
];

/// How wide a letter is, and its lines.
#[rustfmt::skip]
fn letter(one: char) -> Option<Letter> {
    Some(match one {
        'A' => (7., &[&[At(&[(0., 10.), (3.5, 0.), (7., 10.)])], &[At(&[(1.2, 6.6), (5.8, 6.6)])]]),
        'B' => (6.1, &[
            &[At(&[(0., 0.), (0., 10.)])],
            &[At(&[(0., 0.), (3., 0.)]), Arc([3., 2.4, 2.4, 2.4, -90., 90., 9.]), At(&[(0., 4.8)])],
            &[At(&[(0., 4.8), (3.4, 4.8)]), Arc([3.4, 7.4, 2.7, 2.6, -90., 90., 9.]), At(&[(0., 10.)])],
        ]),
        'C' => (6.8, &[&[Arc([3.8, 5., 3.8, 5., -42., -318., 9.])]]),
        'D' => (6.8, &[
            &[At(&[(0., 0.), (0., 10.)])],
            &[At(&[(0., 0.), (2.4, 0.)]), Arc([2.4, 5., 4.4, 5., -90., 90., 9.]), At(&[(0., 10.)])],
        ]),
        'E' => (5.4, &[&[At(&[(5.4, 0.), (0., 0.), (0., 10.), (5.4, 10.)])], &[At(&[(0., 4.8), (4.4, 4.8)])]]),
        'F' => (5.2, &[&[At(&[(5.2, 0.), (0., 0.), (0., 10.)])], &[At(&[(0., 4.8), (4.2, 4.8)])]]),
        'G' => (7.4, &[&[Arc([3.8, 5., 3.8, 5., -42., -345., 9.]), At(&[(7.4, 5.6), (4.4, 5.6)])]]),
        'H' => (6.4, &[
            &[At(&[(0., 0.), (0., 10.)])], &[At(&[(6.4, 0.), (6.4, 10.)])], &[At(&[(0., 4.8), (6.4, 4.8)])],
        ]),
        'I' => (0.4, &[&[At(&[(0.2, 0.), (0.2, 10.)])]]),
        'J' => (4.4, &[&[At(&[(4.4, 0.), (4.4, 7.2)]), Arc([2.2, 7.2, 2.2, 2.8, 0., 170., 9.])]]),
        'K' => (6., &[
            &[At(&[(0., 0.), (0., 10.)])], &[At(&[(5.8, 0.), (0., 6.2)])], &[At(&[(2.1, 4.), (6., 10.)])],
        ]),
        'L' => (5., &[&[At(&[(0., 0.), (0., 10.), (5., 10.)])]]),
        'M' => (8., &[&[At(&[(0., 10.), (0., 0.), (4., 7.), (8., 0.), (8., 10.)])]]),
        'N' => (6.6, &[&[At(&[(0., 10.), (0., 0.), (6.6, 10.), (6.6, 0.)])]]),
        'O' => (7.6, &[O]),
        'P' => (5.9, &[P]),
        'Q' => (7.6, &[O, &[At(&[(4.8, 7.2), (7.4, 10.6)])]]),
        'R' => (6.2, &[P, &[At(&[(3., 5.2), (6.2, 10.)])]]),
        'S' => (5.8, &[&[Arc([2.9, 2.6, 2.6, 2.6, -35., -270., 9.]), Arc([2.9, 7.5, 2.9, 2.5, -90., 150., 9.])]]),
        'T' => (7., &[&[At(&[(0., 0.), (7., 0.)])], &[At(&[(3.5, 0.), (3.5, 10.)])]]),
        'U' => (6.6, &[&[At(&[(0., 0.), (0., 6.7)]), Arc([3.3, 6.7, 3.3, 3.3, 180., 0., 9.]), At(&[(6.6, 0.)])]]),
        'V' => (7., &[&[At(&[(0., 0.), (3.5, 10.), (7., 0.)])]]),
        'W' => (9., &[&[At(&[(0., 0.), (2.3, 10.), (4.5, 2.5), (6.7, 10.), (9., 0.)])]]),
        'X' => (6.4, &[&[At(&[(0., 0.), (6.4, 10.)])], &[At(&[(6.4, 0.), (0., 10.)])]]),
        'Y' => (6.8, &[&[At(&[(0., 0.), (3.4, 5.)])], &[At(&[(6.8, 0.), (3.4, 5.), (3.4, 10.)])]]),
        'Z' => (6.4, &[&[At(&[(0., 0.), (6.4, 0.), (0., 10.), (6.4, 10.)])]]),
        '0' => (6., &[&[Arc([3., 5., 3., 5., -90., 270., 9.])]]),
        '1' => (2.6, &[&[At(&[(0., 2.2), (2.6, 0.), (2.6, 10.)])]]),
        '2' => (6., &[&[Arc([3., 2.9, 2.8, 2.9, -165., 35., 9.]), At(&[(0., 10.), (6., 10.)])]]),
        '3' => (5.8, &[&[Arc([2.8, 2.5, 2.4, 2.5, -155., 85., 9.]), Arc([2.8, 7.4, 3., 2.6, -85., 155., 9.])]]),
        '4' => (6.4, &[&[At(&[(4.8, 10.), (4.8, 0.), (0., 7.), (6.4, 7.)])]]),
        '5' => (5.9, &[&[At(&[(5.2, 0.), (0.8, 0.), (0.5, 4.6)]), Arc([2.8, 6.8, 3.1, 3.2, -125., 150., 9.])]]),
        '6' => (6., &[&[At(&[(4.8, 0.), (2., 3.2), (0.3, 5.8)]), Arc([3., 7., 3., 3., 180., 545., 9.])]]),
        '7' => (6., &[&[At(&[(0., 0.), (6., 0.), (2.2, 10.)])]]),
        '8' => (6., &[&[Arc([3., 2.5, 2.4, 2.5, 90., 450., 9.])], &[Arc([3., 7.5, 3., 2.5, -90., 270., 9.])]]),
        '9' => (6., &[&[Arc([3., 3., 3., 3., 0., -360., 9.]), At(&[(5.6, 6.), (3., 10.)])]]),
        '.' => (0.6, &[&[At(&[(0.1, 9.5), (0.5, 10.)])]]),
        ',' => (1., &[&[At(&[(0.8, 9.4), (0., 11.4)])]]),
        ':' => (0.6, &[&[At(&[(0.1, 3.6), (0.5, 4.)])], &[At(&[(0.1, 9.5), (0.5, 10.)])]]),
        ';' => (1., &[&[At(&[(0.6, 3.6), (1., 4.)])], &[At(&[(0.8, 9.4), (0., 11.4)])]]),
        '!' => (0.6, &[&[At(&[(0.3, 0.), (0.3, 7.)])], &[At(&[(0.1, 9.5), (0.5, 10.)])]]),
        '?' => (5., &[
            &[Arc([2.5, 2.5, 2.4, 2.5, -170., 60., 9.]), At(&[(2.5, 7.)])], &[At(&[(2.3, 9.5), (2.7, 10.)])],
        ]),
        '-' => (4., &[&[At(&[(0., 5.4), (4., 5.4)])]]),
        '+' => (5., &[&[At(&[(0., 5.4), (5., 5.4)])], &[At(&[(2.5, 2.9), (2.5, 7.9)])]]),
        '=' => (5., &[&[At(&[(0., 4.2), (5., 4.2)])], &[At(&[(0., 6.8), (5., 6.8)])]]),
        '/' => (4.6, &[&[At(&[(4.6, 0.), (0., 10.)])]]),
        '(' => (2.2, &[&[Arc([5.4, 5., 5.4, 6., 235., 125., 9.])]]),
        ')' => (2.2, &[&[Arc([-3.2, 5., 5.4, 6., -55., 55., 9.])]]),
        '\'' => (0.4, &[&[At(&[(0.2, 0.), (0.2, 2.6)])]]),
        '"' => (2., &[&[At(&[(0.2, 0.), (0.2, 2.6)])], &[At(&[(1.8, 0.), (1.8, 2.6)])]]),
        '°' => (2.6, &[&[Arc([1.3, 1.3, 1.3, 1.3, -90., 270., 30.])]]),
        '%' => (7., &[
            &[Arc([1.7, 2., 1.7, 2., -90., 270., 24.])],
            &[At(&[(6.4, 0.), (0.6, 10.)])],
            &[Arc([5.3, 8., 1.7, 2., -90., 270., 24.])],
        ]),
        '*' => (4., &[
            &[At(&[(2., 1.), (2., 5.)])], &[At(&[(0.3, 2.), (3.7, 4.)])], &[At(&[(3.7, 2.), (0.3, 4.)])],
        ]),
        '<' => (5., &[&[At(&[(5., 2.), (0., 5.4), (5., 8.8)])]]),
        '>' => (5., &[&[At(&[(0., 2.), (5., 5.4), (0., 8.8)])]]),
        '_' => (6., &[&[At(&[(0., 11.), (6., 11.)])]]),
        '#' => (6.6, &[
            &[At(&[(2.4, 1.), (1.2, 9.)])],
            &[At(&[(5.4, 1.), (4.2, 9.)])],
            &[At(&[(0.4, 3.6), (6.6, 3.6)])],
            &[At(&[(0., 6.6), (6.2, 6.6)])],
        ]),
        '&' => (7., &[&[
            At(&[(7., 10.), (1.6, 3.4)]),
            Arc([3., 2., 1.7, 2., 160., 380., 9.]),
            At(&[(0.8, 6.)]),
            Arc([2.8, 7.6, 2.6, 2.4, 200., 30., 9.]),
            At(&[(6.6, 5.4)]),
        ]]),
        _ => return None,
    })
}

fn drawn(parts: &[Part]) -> Line {
    let mut out = vec![];
    for part in parts {
        match part {
            At(points) => out.extend(points.iter()),
            Arc([x, y, wide, high, begin, end, every]) => {
                out.extend(arc(*x, *y, *wide, *high, *begin, *end, *every));
            }
        }
    }
    out
}

/// What is written instead of a letter that the pen does not know.
fn same(one: char) -> String {
    match one {
        '’' | '‘' => "'",
        '“' | '”' => "\"",
        '–' | '—' => "-",
        '×' => "X",
        '…' => "...",
        '•' => "*",
        _ => return one.into(),
    }
    .into()
}

/// The letter as a capital, when it is one letter then as well.
fn capital(one: char) -> Option<char> {
    let big = one.to_string().up();
    let mut all = big.chars();
    all.next().filter(|_| all.next().is_none())
}

/// The lines of a text, its middle at x,y. `size`: how high a capital letter is, in pixels.
pub fn letters(x: f64, y: f64, text: &str, size: f64) -> Result<Vec<Line>, String> {
    let text: String = text.chars().map(same).collect();
    let known = |one: char| capital(one).and_then(letter);
    if let Some(odd) = text
        .chars()
        .find(|one| !one.is_space() && known(*one).is_none())
    {
        return Err(format!(
            "the pen does not know the letter “{odd}”. Take the text tool of the program for these words"
        ));
    }
    let (k, rows) = (size.max(4.0) / 10.0, text.split('\n').collect::<Vec<_>>());
    let mut out = vec![];
    for (n, row) in rows.iter().enumerate() {
        let (mut spots, mut at) = (vec![], 0.0);
        for one in row.chars() {
            let Some((wide, lines)) = known(one).filter(|_| !one.is_space()) else {
                at += BLANK;
                continue;
            };
            let small = if one.is_alpha() && capital(one) != Some(one) {
                SMALL
            } else {
                1.0
            };
            spots.push((at, small, lines));
            at += wide * small + APART;
        }
        let left = x - (at - APART) * k / 2.0;
        let top = y + (LINES * (n as f64 - (rows.len() as f64 - 1.0) / 2.0) - 5.0) * k;
        for (begin, small, lines) in spots {
            for line in lines {
                let place = |(p, q): Point| {
                    (
                        left + (begin + p * small) * k,
                        top + (10.0 - (10.0 - q) * small) * k,
                    )
                };
                out.push(drawn(line).into_iter().map(place).collect());
            }
        }
    }
    Ok(out)
}

/// A ring, or an oval when `high` is another half than `radius`. It ends a little behind its beginning, so that it is closed and can be filled.
pub fn circle(x: f64, y: f64, radius: f64, high: Option<f64>) -> Line {
    let every = (500.0 / radius.max(10.0)).clamp(3.0, 9.0);
    let high = high.filter(|high| *high != 0.0).unwrap_or(radius);
    arc(x, y, radius, high, -90.0, 278.0, every)
}

/// The edges of a box, a little further than its beginning.
pub fn square(left: f64, top: f64, right: f64, bottom: f64) -> Line {
    vec![
        (left, top),
        (right, top),
        (right, bottom),
        (left, bottom),
        (left, top),
        (left + (right - left).min(6.0), top),
    ]
}

/// How long the pointer takes for a line.
pub fn seconds(line: &[Point]) -> f64 {
    let long: f64 = line
        .windows(2)
        .map(|two| (two[0].0 - two[1].0).hypot(two[0].1 - two[1].1))
        .sum();
    (long / SPEED).max(0.03)
}
