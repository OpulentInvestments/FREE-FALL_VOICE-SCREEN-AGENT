//! Letters: which typeface, how wide a line is, and its glyphs. The widths are those of Qt, to a 64th of a pixel, because lines break by them.

use crate::{
    geometry::{at, even},
    path::Path,
};
use std::{
    cell::{OnceCell, RefCell},
    collections::HashMap,
    ffi::c_void,
    mem::ManuallyDrop,
    path::PathBuf,
    rc::Rc,
    sync::{OnceLock, RwLock},
};
use unicode_segmentation::UnicodeSegmentation;
use windows::{
    Win32::{
        Foundation::{E_NOTIMPL, FALSE, RECT},
        Graphics::{Direct2D::Common::*, DirectWrite::*},
        UI::WindowsAndMessaging::{
            FE_FONTSMOOTHINGCLEARTYPE, SPI_GETFONTSMOOTHINGCONTRAST, SPI_GETFONTSMOOTHINGTYPE,
            SystemParametersInfoW,
        },
    },
    core::{BOOL, HSTRING, Interface, Ref, Result, implement, w},
};
use windows_numerics::Vector2;
use xenode_py::text::is_mark;

/// The file of the bought typeface. It is no part of the source.
static BOUGHT: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Use this typeface, when its file is there. To be called before anything is painted.
pub fn typeface(file: Option<PathBuf>) {
    if let Ok(mut now) = BOUGHT.write() {
        *now = file.filter(|one| one.is_file());
    }
}

/// How far the letters follow the grid of the pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Hinting {
    /// They keep their shape, wherever they stand.
    #[default]
    None,
    /// Only where the typeface itself asks for it.
    Soft,
    /// The same, and their edges are only soft from side to side.
    Upright,
    /// Every stem does, and every letter begins on a whole pixel, as in old programs.
    Full,
}

/// `family`: "" for the typeface of the app, or the name of one that Windows has.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Font {
    pub family: String,
    pub size: i32,
    pub weight: i32,
    pub italic: bool,
    pub signs: bool,
    pub kerning: bool,
    pub hinting: Hinting,
}

pub fn face(size: f64, weight: i32) -> Font {
    Font {
        family: String::new(),
        size: even(size).max(6),
        weight,
        italic: false,
        signs: false,
        kerning: true,
        hinting: Hinting::None,
    }
}

/// Bold letters of a typeface that Windows has.
pub fn bold(family: &str, size: f64, hinting: Hinting) -> Font {
    Font {
        family: family.to_owned(),
        hinting,
        ..face(size, 700)
    }
}

/// The signs of Windows: a gear, a microphone.
pub fn glyphs(size: f64) -> Font {
    Font {
        signs: true,
        ..face(size, 400)
    }
}

impl Font {
    pub fn styled(mut self, italic: bool, family: &str) -> Font {
        self.italic = italic;
        self.family = family.to_owned();
        self
    }

    pub fn advance(&self, text: &str) -> f64 {
        shaped(self, text).width
    }

    pub fn metrics(&self) -> Metrics {
        with(|letters| letters.metrics(self))
    }

    /// How far up and down a line with this text goes: a typeface that stands in for some of its letters may be taller.
    pub fn reaches(&self, text: &str) -> Metrics {
        let mut all = self.metrics();
        if !text.is_ascii() {
            for run in &shaped(self, text).runs {
                let one = of_face(&run.face, run.size as f64);
                all.ascent = all.ascent.max(one.ascent);
                all.descent = all.descent.max(one.descent);
            }
        }
        all
    }

    /// The text, or as much of it as fits, with “…” at its end.
    pub fn elided(&self, text: &str, wide: f64) -> String {
        let made = shaped(self, text);
        if made.width <= wide {
            return text.to_owned();
        }
        let room = wide - self.advance("…");
        let stops = made.stops(text);
        let end = stops
            .windows(2)
            .find(|pair| pair[1].1 >= room)
            .map_or(0, |pair| pair[0].0);
        format!("{}…", &text[..end])
    }
}

/// In pixels, as `QFontMetricsF` has them.
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub ascent: f64,
    pub descent: f64,
    pub cap: f64,
}

impl Metrics {
    pub fn height(self) -> f64 {
        self.ascent + self.descent
    }
}

/// A line with its glyphs, from left to right.
pub struct Shaped {
    pub width: f64,
    pub runs: Vec<Run>,
}

impl Shaped {
    /// Where a caret can stand in the text of this line: (before which byte, how far from its left end), from its first letter to its end.
    pub fn stops(&self, text: &str) -> Vec<(usize, f64)> {
        let mut places = Vec::new();
        let mut units = 0u32;
        for (byte, letter) in text.grapheme_indices(true) {
            places.push((byte, units));
            units += letter.encode_utf16().count() as u32;
        }
        let mut found: Vec<(usize, f64)> = Vec::with_capacity(places.len() + 1);
        for (byte, unit) in &places {
            let Some(run) = self
                .runs
                .iter()
                .find(|run| (run.from..run.from + run.clusters.len() as u32).contains(unit))
            else {
                found.push((*byte, found.last().map_or(0.0, |one| one.1)));
                continue;
            };
            let glyph = run.clusters[(unit - run.from) as usize];
            // Several letters can share one glyph: each gets its part of it
            let same: Vec<u32> = places
                .iter()
                .map(|one| one.1)
                .filter(|one| {
                    one.checked_sub(run.from)
                        .and_then(|n| run.clusters.get(n as usize))
                        .is_some_and(|other| *other == glyph)
                })
                .collect();
            let next = run
                .clusters
                .iter()
                .copied()
                .filter(|one| *one > glyph)
                .min();
            let next = next.map_or(run.advances.len(), usize::from);
            let sum = |glyphs: &[f32]| glyphs.iter().map(|one| *one as f64).sum::<f64>();
            let part = same.iter().position(|one| one == unit).unwrap_or(0) as f64
                / same.len().max(1) as f64;
            let into = sum(&run.advances[..glyph as usize])
                + part * sum(&run.advances[glyph as usize..next]);
            found.push((
                *byte,
                run.x
                    + if run.level % 2 == 1 {
                        run.width - into
                    } else {
                        into
                    },
            ));
        }
        let end = self
            .runs
            .iter()
            .max_by_key(|run| run.from)
            .map_or(0.0, |run| {
                run.x + if run.level % 2 == 1 { 0.0 } else { run.width }
            });
        found.push((text.len(), end));
        found
    }
}

pub struct Run {
    pub face: IDWriteFontFace,
    pub size: f32,
    pub glyphs: Vec<u16>,
    pub advances: Vec<f32>,
    pub offsets: Vec<DWRITE_GLYPH_OFFSET>,
    pub sideways: bool,
    pub level: u32,
    pub hinting: Hinting,
    /// Where it begins, from the start of the line.
    pub x: f64,
    pub width: f64,
    /// The first of its letters, counted as Windows does, and the glyph with which each of them begins.
    from: u32,
    clusters: Vec<u16>,
}

/// A letter as pixels, for one place within a pixel. `x`, `y`: from the pixel in which it begins on the base line.
pub struct Glyph {
    pub x: i32,
    pub y: i32,
    pub wide: i32,
    pub high: i32,
    pub dots: Dots,
}

pub enum Dots {
    /// How much of the ink goes on the red, the green and the blue of each pixel, and on the pixel as a whole.
    Cover(Vec<[u8; 4]>),
    /// A coloured sign, already multiplied with its alpha.
    Coloured(Vec<u32>),
}

/// Typeface, size, glyph, sixth of a pixel, scale.
type Key = (usize, u32, u16, u8, [i32; 2], Hinting);

struct Letters {
    factory: IDWriteFactory5,
    system: IDWriteFontCollection,
    bought: Option<(IDWriteFontCollection, String)>,
    lines: RefCell<HashMap<(Font, String), Rc<Shaped>>>,
    sizes: RefCell<HashMap<Font, Metrics>>,
    glyphs: RefCell<HashMap<Key, Option<Rc<Glyph>>>>,
    /// Which typeface has which letter.
    known: RefCell<HashMap<(String, char), bool>>,
}

/// Who writes what a typeface cannot write, in this order.
const STAND_INS: [&str; 6] = [
    "Tahoma",
    "MS UI Gothic",
    EMOJI,
    "Segoe UI Symbol",
    "Nirmala Text",
    "Malgun Gothic",
];
/// Those of them that have a bold face of their own. The others are only made bold for what is really bold.
const BOLD: [&str; 3] = ["Tahoma", "Nirmala Text", "Malgun Gothic"];
const EMOJI: &str = "Segoe UI Emoji";

/// Signs below U+1F000 that are pictures by themselves.
const PICTURES: [(u32, u32); 40] = [
    (0x231a, 0x231b),
    (0x23e9, 0x23ec),
    (0x23f0, 0x23f0),
    (0x23f3, 0x23f3),
    (0x25fd, 0x25fe),
    (0x2614, 0x2615),
    (0x2648, 0x2653),
    (0x267f, 0x267f),
    (0x2693, 0x2693),
    (0x26a1, 0x26a1),
    (0x26aa, 0x26ab),
    (0x26bd, 0x26be),
    (0x26c4, 0x26c5),
    (0x26ce, 0x26ce),
    (0x26d4, 0x26d4),
    (0x26ea, 0x26ea),
    (0x26f2, 0x26f3),
    (0x26f5, 0x26f5),
    (0x26fa, 0x26fa),
    (0x26fd, 0x26fd),
    (0x2705, 0x2705),
    (0x270a, 0x270b),
    (0x2728, 0x2728),
    (0x274c, 0x274c),
    (0x274e, 0x274e),
    (0x2753, 0x2755),
    (0x2757, 0x2757),
    (0x2795, 0x2797),
    (0x27b0, 0x27b0),
    (0x27bf, 0x27bf),
    (0x2b1b, 0x2b1c),
    (0x2b50, 0x2b50),
    (0x2b55, 0x2b55),
    (0x1f004, 0x1f004),
    (0x1f0cf, 0x1f0cf),
    (0x1f18e, 0x1f18e),
    (0x1f191, 0x1f19a),
    (0x1f1e6, 0x1f202),
    (0x1f300, 0x1f64f),
    (0x1f680, 0x1faff),
];

/// Which script a letter belongs to, by where it stands in Unicode. 0 for what all of them use, such as digits.
fn script(letter: char) -> u32 {
    let code = letter as u32;
    if is_mark(letter) && code < 0x0900 {
        return 0;
    }
    match code {
        0x41..=0x5a
        | 0x61..=0x7a
        | 0xaa
        | 0xba
        | 0xc0..=0xd6
        | 0xd8..=0xf6
        | 0xf8..=0x2af
        | 0x1e00..=0x1eff => 1,
        0x370..=0x3ff if !matches!(code, 0x37e | 0x385 | 0x387) => 2,
        0x400..=0x52f => 3,
        0x531..=0x58f => 4,
        0x590..=0x5ff | 0xfb1d..=0xfb4f => 5,
        0x600..=0x6ff
            if !matches!(
                code,
                0x605 | 0x60c | 0x61b | 0x61f | 0x640 | 0x660..=0x669 | 0x6dd
            ) =>
        {
            6
        }
        0x750..=0x77f | 0x8a0..=0x8ff | 0xfb50..=0xfdff | 0xfe70..=0xfeff => 6,
        0x964 | 0x965 => 0,
        // One script after the other, 128 places each
        0x900..=0xdff => 16 + (code - 0x900) / 0x80,
        0xe00..=0xe7f if code != 0xe3f => 32,
        0xe80..=0xeff => 33,
        0xf00..=0xfff => 34,
        0x1000..=0x109f => 35,
        0x10a0..=0x10ff => 36,
        0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7ff => 37,
        0x1200..=0x139f => 38,
        0x1780..=0x17ff => 39,
        0x3041..=0x309f => 40,
        0x30a1..=0x30fa | 0x30fd..=0x30ff => 41,
        0x2e80..=0x2fdf
        | 0x3005
        | 0x3007
        | 0x3400..=0x9fff
        | 0xf900..=0xfaff
        | 0x20000..=0x3ffff => 42,
        _ => 0,
    }
}

/// The pieces of a text that are of one script each: where the letters of a piece begin, and its first letter that tells the script.
fn pieces(letters: &[char]) -> Vec<(usize, Option<char>)> {
    let mut found = vec![(0, None)];
    let mut now = 0;
    for (n, letter) in letters.iter().enumerate() {
        let next = script(*letter);
        if next == now || next == 0 {
            continue;
        }
        if now == 0 {
            // What stood before it belongs to it
            found[0].1 = Some(*letter);
        } else if is_mark(*letter) {
            continue; // a sign stays with its letter
        } else {
            found.push((n, Some(*letter)));
        }
        now = next;
    }
    found
}

thread_local! {
    static LETTERS: OnceCell<Option<Letters>> = const { OnceCell::new() };
}

fn with<T>(then: impl FnOnce(&Letters) -> T) -> T {
    LETTERS.with(|cell| {
        let letters = cell.get_or_init(|| Letters::new().ok());
        // Without DirectWrite there is no Windows desktop to paint on
        then(letters.as_ref().expect("DirectWrite is a part of Windows"))
    })
}

/// The name of the bought typeface, "" without it.
pub fn family() -> String {
    with(|letters| {
        letters
            .bought
            .as_ref()
            .map_or(String::new(), |one| one.1.clone())
    })
}

pub fn shaped(font: &Font, text: &str) -> Rc<Shaped> {
    with(|letters| {
        let key = (font.clone(), text.to_owned());
        if let Some(known) = letters.lines.borrow().get(&key) {
            return known.clone();
        }
        let made = Rc::new(letters.shape(font, text).unwrap_or(Shaped {
            width: 0.0,
            runs: Vec::new(),
        }));
        let mut lines = letters.lines.borrow_mut();
        if lines.len() > 600 {
            lines.clear();
        }
        lines.insert(key, made.clone());
        made
    })
}

/// Qt cuts to a 64th of a pixel.
fn cut(value: f64) -> f64 {
    (value * 64.0).trunc() / 64.0
}

impl Letters {
    fn new() -> Result<Letters> {
        // SAFETY: plain calls of DirectWrite, whose results live as long as their owners.
        unsafe {
            let factory: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
            let file = BOUGHT.read().ok().and_then(|one| one.clone());
            let bought = file.and_then(|file| Letters::load(&factory, &file).ok());
            let mut system = None;
            factory.GetSystemFontCollection(false, &mut system, false)?;
            Ok(Letters {
                system: system.ok_or(E_NOTIMPL)?.cast()?,
                known: RefCell::default(),
                factory,
                bought,
                lines: RefCell::default(),
                sizes: RefCell::default(),
                glyphs: RefCell::default(),
            })
        }
    }

    unsafe fn load(
        factory: &IDWriteFactory5,
        file: &std::path::Path,
    ) -> Result<(IDWriteFontCollection, String)> {
        // SAFETY: the names and the file outlive the calls that read them.
        unsafe {
            let builder = factory.CreateFontSetBuilder()?;
            let name = HSTRING::from(file.as_os_str());
            builder.AddFontFile(&factory.CreateFontFileReference(&name, None)?)?;
            let collection = factory.CreateFontCollectionFromFontSet(&builder.CreateFontSet()?)?;
            let names = collection.GetFontFamily(0)?.GetFamilyNames()?;
            let mut text = vec![0u16; names.GetStringLength(0)? as usize + 1];
            names.GetString(0, &mut text)?;
            text.pop();
            Ok((collection.cast()?, String::from_utf16_lossy(&text)))
        }
    }

    /// Whether Windows has a typeface of this name.
    fn has_family(&self, name: &str) -> bool {
        let (mut at, mut there) = (0, FALSE);
        // SAFETY: the name and both places outlive the call.
        let asked = unsafe {
            self.system
                .FindFamilyName(&HSTRING::from(name), &mut at, &mut there)
        };
        asked.is_ok() && there.as_bool()
    }

    /// The family that is asked for, and how bold it can be.
    fn choice(&self, font: &Font) -> (Option<&IDWriteFontCollection>, String, i32) {
        // Qt knows two weights of a typeface: this one and a bold one
        if !font.family.is_empty() || font.signs {
            let name = if font.signs {
                "Segoe Fluent Icons"
            } else if self.has_family(&font.family) {
                &font.family
            } else {
                "Tahoma" // as Qt does it for a name that Windows does not know
            };
            return (
                None,
                name.to_owned(),
                if font.weight > 500 { 700 } else { 400 },
            );
        }
        match &self.bought {
            Some((collection, name)) => (
                Some(collection),
                name.clone(),
                if font.weight >= 600 { 700 } else { 400 },
            ),
            // This typeface has no leaning letters. Qt bends those that it has for small texts then, and knows no bold ones
            None if font.italic => (None, "Segoe UI Variable Text".to_owned(), 400),
            None => (
                None,
                if font.size >= 20 {
                    "Segoe UI Variable Display"
                } else {
                    "Segoe UI Variable Text"
                }
                .to_owned(),
                if font.weight > 500 { 700 } else { 400 },
            ),
        }
    }

    fn format(&self, font: &Font) -> Result<IDWriteTextFormat> {
        let (collection, name, weight) = self.choice(font);
        // SAFETY: the name outlives the call.
        unsafe {
            let format = self.factory.CreateTextFormat(
                &HSTRING::from(name),
                collection,
                DWRITE_FONT_WEIGHT(weight),
                if font.italic {
                    DWRITE_FONT_STYLE_ITALIC
                } else {
                    DWRITE_FONT_STYLE_NORMAL
                },
                DWRITE_FONT_STRETCH_NORMAL,
                font.size as f32,
                w!("en-us"),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            Ok(format)
        }
    }

    /// The typeface itself, without what stands in for missing letters.
    fn first(&self, font: &Font) -> Result<IDWriteFontFace> {
        let (collection, name, weight) = self.choice(font);
        // SAFETY: plain calls of DirectWrite with values that outlive them.
        unsafe {
            let collection = collection.unwrap_or(&self.system);
            let (mut at, mut there) = (0, FALSE);
            for one in [name.as_str(), "Segoe UI Variable Text", "Segoe UI"] {
                collection.FindFamilyName(&HSTRING::from(one), &mut at, &mut there)?;
                if there.as_bool() {
                    break;
                }
            }
            collection
                .GetFontFamily(at)?
                .GetFirstMatchingFont(
                    DWRITE_FONT_WEIGHT(weight),
                    DWRITE_FONT_STRETCH_NORMAL,
                    if font.italic {
                        DWRITE_FONT_STYLE_ITALIC
                    } else {
                        DWRITE_FONT_STYLE_NORMAL
                    },
                )?
                .CreateFontFace()
        }
    }

    fn metrics(&self, font: &Font) -> Metrics {
        if let Some(known) = self.sizes.borrow().get(font) {
            return *known;
        }
        let size = font.size as f64;
        let made = self.first(font).map_or(
            Metrics {
                ascent: size,
                descent: size * 0.25,
                cap: size * 0.7,
            },
            |face| of_face(&face, size),
        );
        self.sizes.borrow_mut().insert(font.clone(), made);
        made
    }

    /// Whether a typeface has this letter. `own`: the one of the app, whatever its name is.
    fn has(&self, own: Option<&IDWriteFontFace>, name: &str, letter: char) -> bool {
        let key = (name.to_owned(), letter);
        if let Some(known) = self.known.borrow().get(&key) {
            return *known;
        }
        let ask = || -> Result<bool> {
            // SAFETY: each call writes to one place that lives longer than it.
            unsafe {
                if let Some(face) = own {
                    let mut index = 0u16;
                    face.GetGlyphIndices(&(letter as u32), 1, &mut index)?;
                    return Ok(index != 0);
                }
                let (mut at, mut there) = (0, FALSE);
                self.system
                    .FindFamilyName(&HSTRING::from(name), &mut at, &mut there)?;
                Ok(there.as_bool()
                    && self
                        .system
                        .GetFontFamily(at)?
                        .GetFirstMatchingFont(
                            DWRITE_FONT_WEIGHT_REGULAR,
                            DWRITE_FONT_STRETCH_NORMAL,
                            DWRITE_FONT_STYLE_NORMAL,
                        )?
                        .HasCharacter(letter as u32)?
                        .as_bool())
            }
        };
        let answer = ask().unwrap_or(false);
        let mut known = self.known.borrow_mut();
        if known.len() > 5000 {
            known.clear();
        }
        known.insert(key, answer);
        answer
    }

    /// Which letters another typeface has to write: (where they begin, how many they are, its name, how bold), counted as Windows does.
    ///
    /// As Qt does it: when the typeface cannot write a script, all of that piece goes to the one that can, with its blanks and digits.
    fn stand_ins(&self, font: &Font, text: &str) -> Vec<(u32, u32, &'static str, i32)> {
        if text.is_ascii() {
            return Vec::new();
        }
        let (_, name, _) = self.choice(font);
        let Ok(face) = self.first(font) else {
            return Vec::new();
        };
        let letters: Vec<char> = text.chars().collect();
        let own = |letter: char| self.has(Some(&face), &name, letter);
        let first = |letter: char| {
            STAND_INS
                .into_iter()
                .find(|one| self.has(None, one, letter))
        };
        let pieces = pieces(&letters);
        let mut chosen: Vec<Option<&'static str>> = vec![None; letters.len()];
        for (n, (from, shows)) in pieces.iter().enumerate() {
            let to = pieces.get(n + 1).map_or(letters.len(), |one| one.0);
            let base = shows.filter(|one| !own(*one)).and_then(first);
            for at in *from..to {
                let letter = letters[at];
                let code = letter as u32;
                let hangs = is_mark(letter)
                    || matches!(code, 0x200c | 0x200d | 0xfe00..=0xfe0f | 0x1f3fb..=0x1f3ff);
                chosen[at] = if letters.get(at + 1) == Some(&'\u{fe0f}')
                    || PICTURES.iter().any(|(a, b)| (*a..=*b).contains(&code))
                {
                    Some(EMOJI)
                } else if at > 0 && hangs {
                    chosen[at - 1]
                } else {
                    match base {
                        Some(base) if self.has(None, base, letter) => Some(base),
                        None if own(letter) => None,
                        _ => first(letter),
                    }
                };
            }
        }
        let mut found: Vec<(u32, u32, &'static str, i32)> = Vec::new();
        let mut place = 0;
        for (letter, name) in letters.iter().zip(chosen) {
            let many = letter.len_utf16() as u32;
            if let Some(name) = name {
                match found.last_mut() {
                    Some(last) if last.2 == name && last.0 + last.1 == place => last.1 += many,
                    _ => {
                        let bold = font.weight >= 600 || font.weight > 500 && BOLD.contains(&name);
                        found.push((place, many, name, if bold { 700 } else { 400 }));
                    }
                }
            }
            place += many;
        }
        found
    }

    fn shape(&self, font: &Font, text: &str) -> Result<Shaped> {
        let letters: Vec<u16> = text.encode_utf16().collect();
        if letters.is_empty() {
            return Ok(Shaped {
                width: 0.0,
                runs: Vec::new(),
            });
        }
        let all = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: letters.len() as u32,
        };
        // SAFETY: the layout keeps its own copy of the text, and the collector lives until `Draw` is over.
        unsafe {
            let layout = self
                .factory
                .CreateTextLayout(&letters, &self.format(font)?, 1e6, 1e6)?;
            if !font.kerning {
                let how = self.factory.CreateTypography()?;
                how.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_KERNING,
                    parameter: 0,
                })?;
                layout.SetTypography(&how, all)?;
            }
            for (from, many, name, weight) in self.stand_ins(font, text) {
                let range = DWRITE_TEXT_RANGE {
                    startPosition: from,
                    length: many,
                };
                layout.SetFontCollection(&self.system, range)?;
                layout.SetFontFamilyName(&HSTRING::from(name), range)?;
                layout.SetFontWeight(DWRITE_FONT_WEIGHT(weight), range)?;
            }
            let mut runs = collect(&layout)?;
            runs.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mut x = 0.0;
            for run in &mut runs {
                run.hinting = font.hinting;
                run.x = x;
                run.width = exact(run);
                x += run.width;
            }
            Ok(Shaped { width: x, runs })
        }
    }
}

fn of_face(face: &IDWriteFontFace, size: f64) -> Metrics {
    let mut m = DWRITE_FONT_METRICS::default();
    // SAFETY: `m` is written once and read afterwards.
    unsafe { face.GetMetrics(&mut m) };
    let one = |units: u16| cut(units as f64 * size / m.designUnitsPerEm as f64);
    Metrics {
        ascent: one(m.ascent),
        descent: one(m.descent),
        cap: one(m.capHeight),
    }
}

/// The pixels of a glyph. `sixth`: how far it begins within its first pixel, in sixths. `scale`: across and down.
pub(crate) fn glyph(run: &Run, index: u16, sixth: u8, scale: [f64; 2]) -> Option<Rc<Glyph>> {
    with(|letters| {
        let key = (
            run.face.as_raw() as usize,
            run.size.to_bits(),
            index,
            sixth,
            scale.map(|one| (one * 4096.0) as i32),
            run.hinting,
        );
        if let Some(known) = letters.glyphs.borrow().get(&key) {
            return known.clone();
        }
        let made = letters
            .pixels(run, index, sixth, scale)
            .ok()
            .flatten()
            .map(Rc::new);
        let mut glyphs = letters.glyphs.borrow_mut();
        if glyphs.len() > 4000 {
            glyphs.clear();
        }
        // The typeface has to stay as long as its address is a key
        std::mem::forget(run.face.clone());
        glyphs.insert(key, made.clone());
        made
    })
}

/// Without ClearType letters are grey, and Qt makes their thin parts stronger by this.
pub(crate) const PLAIN: f64 = 2.31;

/// How strongly ClearType mixes letters with their ground, as it is set in Windows. None when it is switched off.
pub(crate) fn smoothing() -> Option<f64> {
    static NOW: OnceLock<Option<f64>> = OnceLock::new();
    *NOW.get_or_init(|| {
        let ask = |what| {
            let mut value = 0u32;
            // SAFETY: Windows writes one number to a place that is large enough.
            unsafe {
                SystemParametersInfoW(what, 0, Some((&raw mut value).cast()), Default::default())
            }
            .ok()?;
            Some(value)
        };
        if ask(SPI_GETFONTSMOOTHINGTYPE)? != FE_FONTSMOOTHINGCLEARTYPE {
            return None;
        }
        let contrast = ask(SPI_GETFONTSMOOTHINGCONTRAST).unwrap_or(1400) as f64 / 1000.0;
        Some(if (1.0..=5.0).contains(&contrast) {
            contrast
        } else {
            1.4
        })
    })
}

impl Letters {
    fn pixels(&self, run: &Run, index: u16, sixth: u8, scale: [f64; 2]) -> Result<Option<Glyph>> {
        let (glyph, advance, offset) = ([index], [0f32], [DWRITE_GLYPH_OFFSET::default()]);
        let one = DWRITE_GLYPH_RUN {
            fontFace: ManuallyDrop::new(Some(run.face.clone())),
            fontEmSize: run.size,
            glyphCount: 1,
            glyphIndices: glyph.as_ptr(),
            glyphAdvances: advance.as_ptr(),
            glyphOffsets: offset.as_ptr(),
            isSideways: run.sideways.into(),
            bidiLevel: 0,
        };
        let way = DWRITE_MATRIX {
            m11: scale[0] as f32,
            m12: 0.0,
            m21: 0.0,
            m22: scale[1] as f32,
            dx: (sixth as i32 * 64 / 6) as f32 / 64.0,
            dy: 0.0,
        };
        // SAFETY: the run points to arrays with one entry each, which live until the end of this function.
        let made = unsafe {
            let layers = run
                .face
                .cast::<IDWriteFontFace2>()
                .is_ok_and(|face| face.IsColorFont().as_bool())
                .then(|| {
                    self.factory.cast::<IDWriteFactory2>().and_then(|factory| {
                        factory.TranslateColorGlyphRun(
                            0.0,
                            0.0,
                            &one,
                            None,
                            DWRITE_MEASURING_MODE_NATURAL,
                            Some(&way),
                            0,
                        )
                    })
                })
                .and_then(Result::ok);
            match layers {
                Some(layers) => self.coloured(&layers, &way),
                None => self.covered(&one, &way, run.hinting).map(|found| {
                    found.map(|(place, cover)| Glyph {
                        x: place.left,
                        y: place.top,
                        wide: place.right - place.left,
                        high: place.bottom - place.top,
                        dots: Dots::Cover(
                            cover
                                .as_chunks::<3>()
                                .0
                                .iter()
                                .map(|c| {
                                    if smoothing().is_some() {
                                        let all = c.iter().map(|one| *one as u32).sum::<u32>() / 3;
                                        return [c[0], c[1], c[2], all as u8];
                                    }
                                    let grey =
                                        (c[0] as u32 * 11 + c[1] as u32 * 16 + c[2] as u32 * 5)
                                            / 32;
                                    let thin = (((255 - grey) as f64 / 255.0).powf(PLAIN) * 2047.0)
                                        .round();
                                    [(255.0 - thin * 255.0 / 2047.0) as u8; 4]
                                })
                                .collect(),
                        ),
                    })
                }),
            }
        };
        drop(ManuallyDrop::into_inner(one.fontFace));
        made
    }

    /// Three parts of cover for each pixel, and where they lie.
    unsafe fn covered(
        &self,
        run: &DWRITE_GLYPH_RUN,
        way: &DWRITE_MATRIX,
        hinting: Hinting,
    ) -> Result<Option<(RECT, Vec<u8>)>> {
        let (render, measure, fit) = match hinting {
            Hinting::None => (
                DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
                DWRITE_MEASURING_MODE_NATURAL,
                DWRITE_GRID_FIT_MODE_DISABLED,
            ),
            Hinting::Soft => (
                DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
                DWRITE_MEASURING_MODE_NATURAL,
                DWRITE_GRID_FIT_MODE_DEFAULT,
            ),
            Hinting::Upright => (
                DWRITE_RENDERING_MODE_NATURAL,
                DWRITE_MEASURING_MODE_NATURAL,
                DWRITE_GRID_FIT_MODE_DEFAULT,
            ),
            Hinting::Full => (
                DWRITE_RENDERING_MODE_GDI_CLASSIC,
                DWRITE_MEASURING_MODE_GDI_CLASSIC,
                DWRITE_GRID_FIT_MODE_DEFAULT,
            ),
        };
        // SAFETY: the run is valid for the time of this call, and the array has as many places as the bounds say.
        unsafe {
            let analysis = self
                .factory
                .cast::<IDWriteFactory2>()?
                .CreateGlyphRunAnalysis(
                    run,
                    Some(way),
                    render,
                    measure,
                    fit,
                    DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE,
                    0.0,
                    0.0,
                )?;
            let place = analysis.GetAlphaTextureBounds(DWRITE_TEXTURE_CLEARTYPE_3x1)?;
            let (wide, high) = (place.right - place.left, place.bottom - place.top);
            if wide <= 0 || high <= 0 {
                return Ok(None);
            }
            let mut cover = vec![0u8; (wide * high * 3) as usize];
            analysis.CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &place, &mut cover)?;
            Ok(Some((place, cover)))
        }
    }

    /// A sign of several colours: one layer over the other.
    unsafe fn coloured(
        &self,
        layers: &IDWriteColorGlyphRunEnumerator,
        way: &DWRITE_MATRIX,
    ) -> Result<Option<Glyph>> {
        let mut found: Vec<(RECT, Vec<u8>, [f32; 4])> = Vec::new();
        // SAFETY: each layer is valid until the next one is asked for.
        unsafe {
            while layers.MoveNext()?.as_bool() {
                let layer = &*layers.GetCurrentRun()?;
                if let Some((place, cover)) = self.covered(&layer.glyphRun, way, Hinting::None)? {
                    let c = layer.runColor;
                    found.push((place, cover, [c.r, c.g, c.b, c.a]));
                }
            }
        }
        let Some(all) = found.iter().map(|one| one.0).reduce(|a, b| RECT {
            left: a.left.min(b.left),
            top: a.top.min(b.top),
            right: a.right.max(b.right),
            bottom: a.bottom.max(b.bottom),
        }) else {
            return Ok(None);
        };
        let (wide, high) = (all.right - all.left, all.bottom - all.top);
        let mut dots = vec![0u32; (wide * high) as usize];
        for (place, cover, colour) in found {
            let across = (place.right - place.left) as usize;
            for (n, c) in cover.as_chunks::<3>().0.iter().enumerate() {
                let share = c.iter().map(|one| *one as f32).sum::<f32>() / 765.0 * colour[3];
                let (x, y) = (n % across, n / across);
                let at = (y as i32 + place.top - all.top) * wide + x as i32 + place.left - all.left;
                let part = |value: f32| (value * share * 255.0 + 0.5) as u32;
                let ink = part(1.0) << 24
                    | part(colour[0]) << 16
                    | part(colour[1]) << 8
                    | part(colour[2]);
                dots[at as usize] = crate::raster::over(dots[at as usize], ink);
            }
        }
        Ok(Some(Glyph {
            x: all.left,
            y: all.top,
            wide,
            high,
            dots: Dots::Coloured(dots),
        }))
    }
}

/// The outline of a whole run, its base line beginning at 0,0. For letters that are too large to be kept as pixels.
pub(crate) fn outline(run: &Run) -> Path {
    let path = Rc::new(RefCell::new(Path::new()));
    let sink: ID2D1SimplifiedGeometrySink = Drawn(path.clone()).into();
    // SAFETY: the arrays of the run have as many entries as it has glyphs, and the sink lives until the call is over.
    unsafe {
        _ = run.face.GetGlyphRunOutline(
            run.size,
            run.glyphs.as_ptr(),
            Some(run.advances.as_ptr()),
            Some(run.offsets.as_ptr()),
            run.glyphs.len() as u32,
            run.sideways,
            run.level % 2 == 1,
            &sink,
        );
    }
    drop(sink);
    path.take()
}

#[implement(ID2D1SimplifiedGeometrySink)]
struct Drawn(Rc<RefCell<Path>>);

impl ID2D1SimplifiedGeometrySink_Impl for Drawn_Impl {
    fn SetFillMode(&self, _: D2D1_FILL_MODE) {}

    fn SetSegmentFlags(&self, _: D2D1_PATH_SEGMENT) {}

    fn BeginFigure(&self, from: &Vector2, _: D2D1_FIGURE_BEGIN) {
        self.0
            .borrow_mut()
            .move_to(at(from.X as f64, from.Y as f64));
    }

    fn AddLines(&self, points: *const Vector2, many: u32) {
        // SAFETY: DirectWrite says how many there are.
        for one in unsafe { std::slice::from_raw_parts(points, many as usize) } {
            self.0.borrow_mut().line_to(at(one.X as f64, one.Y as f64));
        }
    }

    fn AddBeziers(&self, curves: *const D2D1_BEZIER_SEGMENT, many: u32) {
        let point = |one: Vector2| at(one.X as f64, one.Y as f64);
        // SAFETY: DirectWrite says how many there are.
        for one in unsafe { std::slice::from_raw_parts(curves, many as usize) } {
            self.0
                .borrow_mut()
                .curve_to(point(one.point1), point(one.point2), point(one.point3));
        }
    }

    fn EndFigure(&self, _: D2D1_FIGURE_END) {
        self.0.borrow_mut().close();
    }

    fn Close(&self) -> Result<()> {
        Ok(())
    }
}

/// Whole pixels, as old programs set their letters. None when the typeface cannot tell.
fn stiff(run: &Run) -> Option<Vec<f32>> {
    let mut m = DWRITE_FONT_METRICS::default();
    let mut all = vec![DWRITE_GLYPH_METRICS::default(); run.glyphs.len()];
    // SAFETY: both arrays have as many places as there are glyphs.
    unsafe {
        run.face.GetMetrics(&mut m);
        run.face
            .GetGdiCompatibleGlyphMetrics(
                run.size,
                1.0,
                None,
                true,
                run.glyphs.as_ptr(),
                run.glyphs.len() as u32,
                all.as_mut_ptr(),
                run.sideways,
            )
            .ok()?;
    }
    let one = |units: u32| units as f32 * run.size / m.designUnitsPerEm.max(1) as f32;
    Some(all.iter().map(|glyph| one(glyph.advanceWidth)).collect())
}

/// Each glyph as wide as Qt makes it. Gives the width of all.
fn exact(run: &mut Run) -> f64 {
    if run.hinting == Hinting::Full
        && let Some(all) = stiff(run)
    {
        run.advances = all.iter().map(|one| cut(*one as f64) as f32).collect();
        return run.advances.iter().map(|one| *one as f64).sum();
    }
    let mut m = DWRITE_FONT_METRICS::default();
    let mut plain = vec![0i32; run.glyphs.len()];
    // SAFETY: both arrays have as many places as there are glyphs.
    let known = unsafe {
        run.face.GetMetrics(&mut m);
        run.face.cast::<IDWriteFontFace1>().and_then(|face| {
            face.GetDesignGlyphAdvances(
                run.glyphs.len() as u32,
                run.glyphs.as_ptr(),
                plain.as_mut_ptr(),
                run.sideways,
            )
        })
    };
    let mut width = 0.0;
    for (advance, units) in run.advances.iter_mut().zip(&plain) {
        if known.is_ok() && m.designUnitsPerEm > 0 {
            let natural = *units as f64 * run.size as f64 / m.designUnitsPerEm as f64;
            // What the neighbours have pulled it closer
            let pulled = ((*advance as f64 - natural) * 64.0).round() / 64.0;
            *advance = (cut(natural) + pulled) as f32;
        }
        width += *advance as f64;
    }
    width
}

fn collect(layout: &IDWriteTextLayout) -> Result<Vec<Run>> {
    let found = Rc::new(RefCell::new(Vec::new()));
    let collector: IDWriteTextRenderer = Collector(found.clone()).into();
    // SAFETY: the collector is alive until this returns.
    unsafe { layout.Draw(None, &collector, 0.0, 0.0)? };
    drop(collector);
    Ok(found.take())
}

#[implement(IDWriteTextRenderer)]
struct Collector(Rc<RefCell<Vec<Run>>>);

impl IDWritePixelSnapping_Impl for Collector_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const c_void) -> Result<BOOL> {
        Ok(true.into())
    }

    fn GetCurrentTransform(&self, _: *const c_void, transform: *mut DWRITE_MATRIX) -> Result<()> {
        // SAFETY: DirectWrite gives a valid place to write to.
        unsafe {
            *transform = DWRITE_MATRIX {
                m11: 1.0,
                m22: 1.0,
                ..Default::default()
            }
        };
        Ok(())
    }

    fn GetPixelsPerDip(&self, _: *const c_void) -> Result<f32> {
        Ok(1.0)
    }
}

impl IDWriteTextRenderer_Impl for Collector_Impl {
    fn DrawGlyphRun(
        &self,
        _: *const c_void,
        x: f32,
        _: f32,
        _: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        about: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _: Ref<windows::core::IUnknown>,
    ) -> Result<()> {
        // SAFETY: DirectWrite gives valid descriptions, with as many entries as they say, for the time of this call.
        unsafe {
            let (run, about) = (&*run, &*about);
            let many = run.glyphCount as usize;
            let Some(face) = run.fontFace.as_ref() else {
                return Ok(());
            };
            if many == 0 {
                return Ok(());
            }
            let advances = std::slice::from_raw_parts(run.glyphAdvances, many).to_vec();
            let wide: f32 = advances.iter().sum();
            let level = run.bidiLevel;
            self.0.borrow_mut().push(Run {
                face: face.clone(),
                size: run.fontEmSize,
                glyphs: std::slice::from_raw_parts(run.glyphIndices, many).to_vec(),
                offsets: if run.glyphOffsets.is_null() {
                    vec![DWRITE_GLYPH_OFFSET::default(); many]
                } else {
                    std::slice::from_raw_parts(run.glyphOffsets, many).to_vec()
                },
                advances,
                sideways: run.isSideways.as_bool(),
                level,
                hinting: Hinting::None,
                // What is read from right to left begins at its right end
                x: (x - if level % 2 == 1 { wide } else { 0.0 }) as f64,
                width: wide as f64,
                from: about.textPosition,
                clusters: std::slice::from_raw_parts(about.clusterMap, about.stringLength as usize)
                    .to_vec(),
            });
        }
        Ok(())
    }

    fn DrawUnderline(
        &self,
        _: *const c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_UNDERLINE,
        _: Ref<windows::core::IUnknown>,
    ) -> Result<()> {
        Ok(())
    }

    fn DrawStrikethrough(
        &self,
        _: *const c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_STRIKETHROUGH,
        _: Ref<windows::core::IUnknown>,
    ) -> Result<()> {
        Ok(())
    }

    fn DrawInlineObject(
        &self,
        _: *const c_void,
        _: f32,
        _: f32,
        _: Ref<IDWriteInlineObject>,
        _: BOOL,
        _: BOOL,
        _: Ref<windows::core::IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
}
