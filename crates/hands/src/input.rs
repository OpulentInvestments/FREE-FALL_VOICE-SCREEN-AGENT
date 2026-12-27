//! What is sent to Windows for a key, a letter, a click, a way of the pointer. Only the lists of it: nothing here sends anything.

/// Marks what we send, so that it is never taken for the hand of the user.
pub const OURS: usize = 0x05C7_D1FE;

pub const SHIFT: u16 = 0x10;
pub const CTRL: u16 = 0x11;
pub const ALT: u16 = 0x12;
pub const ALT_RIGHT: u16 = 0xA5;
pub const WIN: u16 = 0x5B;
pub const ENTER: u16 = 0x0D;
pub const ESCAPE: u16 = 0x1B;
pub const TAB: u16 = 0x09;
pub const DELETE: u16 = 0x2E;
pub const END: u16 = 0x23;
pub const LEFT: u16 = 0x25;
pub const RIGHT: u16 = 0x27;
pub const PAGE_UP: u16 = 0x21;
pub const PAGE_DOWN: u16 = 0x22;

/// One thing that is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A key by its number. `far`: one of the block between the letters and the numbers.
    Key { code: u16, up: bool, far: bool },
    /// A letter without a key: one unit of UTF-16.
    Letter { unit: u16, up: bool },
    /// The pointer goes there: in the 65,536 steps that Windows counts over all screens together.
    Move { x: i32, y: i32 },
    /// One of the buttons goes down or up.
    Button { which: Which, up: bool },
    /// The wheel. Positive: down, or to the right.
    Wheel { notches: i32, sideways: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Left,
    Right,
    Middle,
}

impl Event {
    /// It only lets something go. That is never held back, whoever has said stop.
    pub fn lets_go(self) -> bool {
        matches!(
            self,
            Event::Key { up: true, .. }
                | Event::Letter { up: true, .. }
                | Event::Button { up: true, .. }
        )
    }

    /// What lets it go again. None for what does not stay down.
    pub fn up(self) -> Option<Event> {
        match self {
            Event::Key { code, far, .. } => Some(Event::Key {
                code,
                up: true,
                far,
            }),
            Event::Letter { unit, .. } => Some(Event::Letter { unit, up: true }),
            Event::Button { which, .. } => Some(Event::Button { which, up: true }),
            Event::Move { .. } | Event::Wheel { .. } => None,
        }
    }
}

/// Keys of the block between the letters and the numbers, and those that are there twice: the arrows, home, end, insert, delete, the Windows
/// keys, the menu key, Ctrl and Alt at the right.
const FAR: &[u16] = &[
    0x25, 0x26, 0x27, 0x28, 0x2D, 0x2E, 0x24, 0x23, 0x21, 0x22, 0x5B, 0x5C, 0x5D, 0xA3, 0xA5,
];

pub fn key(code: u16, up: bool) -> Event {
    Event::Key {
        code,
        up,
        far: FAR.contains(&code),
    }
}

/// Keys that are held down in this order, and let go the other way round.
pub fn chord(codes: &[u16]) -> Vec<Event> {
    let down = codes.iter().map(|code| key(*code, false));
    let up = codes.iter().rev().map(|code| key(*code, true));
    down.chain(up).collect()
}

/// The same for a shortcut of a window, such as Alt and an arrow: there the arrows of the number block count as well.
pub fn shortcut(codes: &[u16]) -> Vec<Event> {
    let mut all = chord(codes);
    for one in &mut all {
        if let Event::Key { far, .. } = one {
            *far = false;
        }
    }
    all
}

/// The number of a key by its name, as the plan and the model write it: "enter", "f5", "a".
pub fn code_of(name: &str) -> Option<u16> {
    Some(match name {
        "enter" | "numpadenter" => ENTER,
        "escape" => ESCAPE,
        "tab" => TAB,
        "space" => 0x20,
        "backspace" => 0x08,
        "delete" => DELETE,
        "up" => 0x26,
        "down" => 0x28,
        "left" => LEFT,
        "right" => RIGHT,
        "home" => 0x24,
        "end" => END,
        "pageup" => PAGE_UP,
        "pagedown" => PAGE_DOWN,
        "insert" => 0x2D,
        "menu" => 0x5D,
        "plus" => 0xBB,
        "minus" => 0xBD,
        "comma" => 0xBC,
        "period" => 0xBE,
        "slash" => 0xBF,
        "backslash" => 0xDC,
        "semicolon" => 0xBA,
        "quote" => 0xDE,
        "backtick" => 0xC0,
        "bracketleft" => 0xDB,
        "bracketright" => 0xDD,
        "ctrl" => CTRL,
        "shift" => SHIFT,
        "alt" => ALT,
        "win" => WIN,
        "numpadmultiply" => 0x6A,
        "numpadplus" => 0x6B,
        "numpadminus" => 0x6D,
        "numpadperiod" => 0x6E,
        "numpadslash" => 0x6F,
        _ => {
            let number = |start: &str| name.strip_prefix(start)?.parse::<u16>().ok();
            if let Some(n) = number("f").filter(|n| (1..=12).contains(n)) {
                return Some(0x6F + n);
            }
            if let Some(n) = number("numpad").filter(|n| *n < 10) {
                return Some(0x60 + n);
            }
            let mut letters = name.chars();
            let one = letters.next()?;
            if letters.next().is_some() || !one.is_ascii() {
                return None;
            }
            one.to_ascii_uppercase() as u16
        }
    })
}

/// The events for one letter. `newline`: the keys that are held and pressed for the end of a line.
pub fn letter(one: char, newline: &[u16]) -> Vec<Event> {
    if one == '\n' {
        return chord(newline);
    }
    let mut units = [0; 2];
    one.encode_utf16(&mut units)
        .iter()
        .flat_map(|unit| [false, true].map(|up| Event::Letter { unit: *unit, up }))
        .collect()
}

/// The same with the keys of the keyboard, as far as it has the letter. Programs that read the keys themselves, such as Blender, a game or a
/// remote screen, get nothing at all of a letter that comes without a key. `found`: the key of this letter, and what is held with it (1 Shift, 2
/// Ctrl, 4 Alt). `caps`: caps lock is on, which turns the letters around.
pub fn stroke(one: char, newline: &[u16], found: Option<(u8, u8)>, caps: bool) -> Vec<Event> {
    let found = found
        .filter(|_| one != '\n')
        .filter(|(_, held)| matches!(held, 0 | 1 | 6 | 7));
    let Some((code, mut held)) = found else {
        return letter(one, newline); // it is on no key
    };
    if caps && one.is_alphabetic() {
        held ^= 1;
    }
    let mut keys = Vec::new();
    if held & 1 != 0 {
        keys.push(SHIFT);
    }
    if held & 6 != 0 {
        keys.push(ALT_RIGHT);
    }
    keys.push(code as u16);
    chord(&keys)
}

pub fn button(which: Which, up: bool) -> Event {
    Event::Button { which, up }
}

/// How a control is used with the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum How {
    #[default]
    Click,
    Double,
    Right,
    /// The pointer only goes there.
    Move,
}

impl How {
    pub fn named(name: &str) -> How {
        match name {
            "double" => How::Double,
            "right" => How::Right,
            "move" => How::Move,
            _ => How::Click,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            How::Click => "click",
            How::Double => "double",
            How::Right => "right",
            How::Move => "move",
        }
    }
}

/// How fast the pointer goes, and how long that takes at least and at most.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// Pixels in a second.
    pub speed: f64,
    pub least: f64,
    pub most: f64,
}

impl Pace {
    /// So that somebody can follow it with their eyes.
    pub const CALM: Pace = Pace {
        speed: 2600.0,
        least: 0.12,
        most: 0.45,
    };
    /// To a place that was looked at a moment ago.
    pub const QUICK: Pace = Pace {
        speed: 6500.0,
        least: 0.07,
        most: 0.2,
    };
    /// With something in its hand.
    pub const LOADED: Pace = Pace {
        speed: 1200.0,
        least: 0.35,
        most: 1.2,
    };
    /// Along a line that is drawn.
    pub const DRAWING: Pace = Pace {
        speed: 1500.0,
        least: 0.02,
        most: 0.5,
    };
}

/// The points of a way, each with its time after the start: fast at first, and slower towards the end.
pub fn way(from: (i32, i32), to: (f64, f64), pace: Pace) -> Vec<((f64, f64), f64)> {
    let (dx, dy) = (to.0 - from.0 as f64, to.1 - from.1 as f64);
    let long = (dx.hypot(dy) / pace.speed).clamp(pace.least, pace.most);
    let steps = ((long / 0.008) as i32).max(6);
    (1..=steps)
        .map(|n| {
            let part = n as f64 / steps as f64;
            let eased = 1.0 - (1.0 - part).powi(3);
            let place = (from.0 as f64 + dx * eased, from.1 as f64 + dy * eased);
            (place, long * part)
        })
        .collect()
}

/// The pointer goes to this pixel. `room`: all screens together, as left, top, width and height.
pub fn to(x: f64, y: f64, [left, top, wide, high]: [i32; 4]) -> Event {
    let along = |value: f64, from: i32, size: i32| {
        let step = (value - from as f64) * 65535.0 / (size - 1).max(1) as f64;
        (step.round_ties_even() as i64).clamp(0, 65535) as i32
    };
    Event::Move {
        x: along(x, left, wide),
        y: along(y, top, high),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_go_down_in_order_and_up_the_other_way_round() {
        let codes: Vec<(u16, bool)> = chord(&[CTRL, SHIFT, 0x54])
            .into_iter()
            .map(|one| match one {
                Event::Key { code, up, .. } => (code, up),
                _ => panic!("only keys"),
            })
            .collect();
        assert_eq!(
            codes,
            [
                (CTRL, false),
                (SHIFT, false),
                (0x54, false),
                (0x54, true),
                (SHIFT, true),
                (CTRL, true)
            ]
        );
    }

    #[test]
    fn every_letter_comes_and_goes() {
        let both = |unit| [false, true].map(|up| Event::Letter { unit, up });
        assert_eq!(letter('வ', &[ENTER]), both(0xBB5));
        // One outside of the first 65,536 needs two units
        assert_eq!(
            letter('😀', &[ENTER]),
            [both(0xD83D), both(0xDE00)].concat()
        );
        assert_eq!(letter('\n', &[SHIFT, ENTER]), chord(&[SHIFT, ENTER]));
    }

    #[test]
    fn a_key_is_taken_where_the_keyboard_has_one() {
        assert_eq!(
            stroke('a', &[ENTER], Some((0x41, 0)), false),
            chord(&[0x41])
        );
        assert_eq!(
            stroke('A', &[ENTER], Some((0x41, 1)), false),
            chord(&[SHIFT, 0x41])
        );
        assert_eq!(
            stroke('a', &[ENTER], Some((0x41, 0)), true),
            chord(&[SHIFT, 0x41])
        );
        assert_eq!(stroke('5', &[ENTER], Some((0x35, 0)), true), chord(&[0x35]));
        assert_eq!(
            stroke('€', &[ENTER], Some((0x45, 6)), false),
            chord(&[ALT_RIGHT, 0x45])
        );
        assert_eq!(stroke('வ', &[ENTER], None, false), letter('வ', &[ENTER]));
        assert_eq!(
            stroke('x', &[ENTER], Some((0x58, 2)), false),
            letter('x', &[ENTER])
        );
    }

    #[test]
    fn names_of_keys() {
        assert_eq!(code_of("f12"), Some(0x7B));
        assert_eq!(code_of("numpad7"), Some(0x67));
        assert_eq!(code_of("t"), Some(0x54));
        assert_eq!(code_of("f13"), None);
        assert_eq!(code_of("hello"), None);
    }

    #[test]
    fn the_way_ends_where_it_should() {
        let all = way((100, 100), (900.0, 500.0), Pace::CALM);
        assert_eq!(all.last().expect("a way").0, (900.0, 500.0));
        assert!(all.windows(2).all(|two| two[0].1 < two[1].1));
        assert!((all.last().expect("a way").1 - 800f64.hypot(400.0) / 2600.0).abs() < 1e-9);
        assert_eq!(way((0, 0), (3.0, 0.0), Pace::QUICK).len(), 8);
        let room = [0, 0, 2560, 1440];
        assert_eq!(to(0.0, 1439.0, room), Event::Move { x: 0, y: 65535 });
        assert_eq!(to(-50.0, 720.0, room), Event::Move { x: 0, y: 32790 });
    }
}
