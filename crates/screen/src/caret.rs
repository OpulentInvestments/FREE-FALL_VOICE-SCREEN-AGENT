//! The text field with the cursor: what stands around the cursor, and words that are selected by their text. Nothing in a password field is ever
//! read.

use crate::{
    Seen,
    tree::{self, Element, FIELDS, NAME, VALUE, session, there, within},
    windows as wins,
};
use windows::{Win32::UI::Accessibility::*, core::BSTR};
use xenode_mind::{
    rows::{DOC, role},
    window::Window,
};
use xenode_py::Str;

/// Letters of a text that is searched. A longer one is written to, but not changed.
pub const LIMIT: usize = 200_000;

const ENABLED: i32 = 30010;
const HANDLE: i32 = 30020;
const CAN_HOLD: i32 = 30043;
const READONLY: i32 = 30046;
const ABOUT: i32 = 30102;
/// The style of a classic field with several lines.
const MULTILINE: u32 = 4;

/// Where the cursor is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    /// All of the text, when that was wanted, or when the app does not tell where the cursor is.
    pub text: String,
    /// What stands left of the cursor. None: the app does not tell.
    pub before: Option<String>,
    /// What is selected.
    pub chosen: String,
    /// The next letter.
    pub after: String,
    /// It can have several lines.
    pub lines: bool,
    /// The name of the field.
    pub name: String,
}

/// What the keyboard goes to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Caret {
    /// No field for text.
    #[default]
    Nowhere,
    /// A field for a password.
    Secret,
    In(Spot),
}

/// Whether somebody can type into this control. Err: what it is instead.
pub fn takes(el: &Element, win: &Window) -> Seen<Result<(), Caret>> {
    if !within(el, win)? {
        return Ok(Err(Caret::Nowhere));
    }
    if !tree::open(el)? {
        return Ok(Err(Caret::Secret));
    }
    let kind = tree::kind(el)?;
    // A web page is to be read
    let page = kind == DOC
        && (wins::class(win.hwnd) == "Chrome_WidgetWin_1" || tree::process(el)? != win.pid);
    let field = role(kind).is_some_and(|one| FIELDS.contains(&one));
    let fixed = tree::flag(el, CAN_HOLD, false)? == Some(true)
        && tree::flag(el, READONLY, false)? == Some(true);
    if !field || page || tree::flag(el, ENABLED, false)? != Some(true) || fixed {
        return Ok(Err(Caret::Nowhere));
    }
    Ok(Ok(()))
}

/// The text field with the cursor, if there is one.
fn focused(win: &Window) -> Seen<Result<Element, Caret>> {
    let Some(el) = session(win.hwnd)?.focused()? else {
        return Ok(Err(Caret::Nowhere));
    };
    Ok(takes(&el, win)?.map(|()| el))
}

/// The words of a part, with one kind of blanks and of line ends.
fn read(part: &IUIAutomationTextRange, most: usize) -> windows::core::Result<String> {
    // SAFETY: a plain question.
    let text = unsafe { part.GetText(most as i32)? }.to_string();
    Ok(plain(&text))
}

fn plain(text: &str) -> String {
    text.replace(['\u{fffc}', '\u{a0}'], " ")
        .replace("\r\n", "\n")
        .replace(['\r', '\u{b}'], "\n")
}

/// What stands around the cursor. None when there is no cursor.
fn around(el: &Element, size: Option<usize>, spot: &mut Spot) -> Seen<Option<()>> {
    let Some(pattern) = tree::text_pattern(el)? else {
        return Ok(None);
    };
    // SAFETY: plain calls. Everything they give counts its own uses.
    unsafe {
        let Some(found) = there(pattern.GetSelection())? else {
            return Ok(None);
        };
        if found.Length()? == 0 {
            return Ok(None);
        }
        let (cursor, page) = (found.GetElement(0)?, pattern.DocumentRange()?);
        let (left, right) = (cursor.Clone()?, cursor.Clone()?);
        let (start, end) = (TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End);
        left.MoveEndpointByRange(end, &cursor, start)?; // nothing yet, right before the cursor
        match size {
            Some(size) => {
                left.MoveEndpointByUnit(start, TextUnit_Character, -(size as i32))?;
            }
            None => {
                left.MoveEndpointByRange(start, &page, start)?;
                spot.text = read(&page, LIMIT)?;
            }
        }
        right.MoveEndpointByRange(start, &cursor, end)?;
        right.MoveEndpointByUnit(end, TextUnit_Character, 1)?;
        spot.chosen = read(&cursor, LIMIT)?;
        spot.after = read(&right, 2)?;
        spot.before = Some(read(&left, LIMIT)?);
    }
    Ok(Some(()))
}

/// The field with the cursor. `size`: so many letters before the cursor. None: all of the text.
pub fn caret(win: &Window, size: Option<usize>) -> Seen<Caret> {
    match focused(win)? {
        Ok(el) => Ok(Caret::In(spot(&el, size)?)),
        Err(other) => Ok(other),
    }
}

/// What stands around the cursor in this field.
pub fn spot(el: &Element, size: Option<usize>) -> Seen<Spot> {
    let classic = || -> Seen<bool> {
        let handle = tree::number(el, HANDLE, false)?.unwrap_or(0) as isize;
        Ok(handle != 0
            && wins::class(handle).low() == "edit"
            && wins::style(handle) & MULTILINE != 0)
    };
    let about = || -> Seen<bool> {
        let about = tree::words(el, ABOUT, false)?;
        Ok(about.replace(' ', "").low().contains("multiline=true"))
    };
    let lines = tree::kind(el)? == DOC || about()? || classic()?;
    let mut spot = Spot {
        name: tree::words(el, NAME, false)?,
        ..Spot::default()
    };
    if !matches!(around(el, size, &mut spot), Ok(Some(()))) {
        spot = Spot {
            text: tree::words(el, VALUE, false)?,
            name: spot.name,
            ..Spot::default()
        };
    }
    let several = |text: &str| text.contains('\n');
    spot.lines = lines || several(&spot.text) || spot.before.as_deref().is_some_and(several);
    Ok(spot)
}

/// The words that stand somewhere, and how often they stand before that.
pub type At<'a> = (&'a str, usize);

/// Select from one place to another. As with the mouse, nothing is typed. False when they are not there.
pub fn choose(win: &Window, first: At, last: At) -> Seen<bool> {
    match focused(win)? {
        Ok(el) => choose_in(&el, first, last),
        Err(_) => Ok(false),
    }
}

/// The same in this field.
pub fn choose_in(el: &Element, first: At, last: At) -> Seen<bool> {
    let Some(pattern) = tree::text_pattern(el)? else {
        return Ok(false);
    };
    let (start, end) = (TextPatternRangeEndpoint_Start, TextPatternRangeEndpoint_End);
    // SAFETY: plain calls. Everything they give counts its own uses.
    unsafe {
        let page = pattern.DocumentRange()?;
        let spot = |(words, nth): At| -> Seen<Option<IUIAutomationTextRange>> {
            let (area, words) = (page.Clone()?, BSTR::from(words));
            let mut part = None;
            for _ in 0..=nth {
                let Some(found) = there(area.FindText(&words, false, false))? else {
                    return Ok(None);
                };
                area.MoveEndpointByRange(start, &found, end)?;
                part = Some(found);
            }
            Ok(part)
        };
        let Some(begin) = spot(first)? else {
            return Ok(false);
        };
        if last != first {
            let Some(until) = spot(last)? else {
                return Ok(false);
            };
            begin.MoveEndpointByRange(end, &until, end)?;
        }
        begin.Select()?;
        begin.ScrollIntoView(false)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn lines_and_blanks_are_of_one_kind() {
        assert_eq!(
            super::plain("a\u{a0}b\r\nc\rd\u{b}e\u{fffc}\n"),
            "a b\nc\nd\ne \n"
        );
    }
}
