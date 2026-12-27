//! The controls of a window, as their app tells Windows about them (UI Automation). Nothing in a password field is ever read.

use crate::{Seen, Unseen, windows as wins};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::POINT,
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
            Ole::{
                SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
                SafeArrayUnaccessData,
            },
            Variant::{VARIANT, VT_ARRAY, VT_BOOL, VT_BSTR, VT_I4, VT_R8},
        },
        UI::Accessibility::*,
    },
    core::{BSTR, Interface},
};
use xenode_mind::{
    rows::{BUTTON, CELL, COMBO, DOC, EDIT, LINK, OPTION, Rect, Row, TEXT, role},
    window::Window,
};
use xenode_py::{re, text::Str};

pub type Element = IUIAutomationElement;

// What can be asked of a control, by the numbers of UI Automation.
pub const PLACE: i32 = 30001;
const PROCESS: i32 = 30002;
pub(crate) const KIND: i32 = 30003;
pub const NAME: i32 = 30005;
pub const FOCUSED: i32 = 30008;
pub(crate) const ENABLED: i32 = 30010;
const ID: i32 = 30011;
const CLASS: i32 = 30012;
const HELP: i32 = 30013;
pub(crate) const SECRET: i32 = 30019;
pub(crate) const HIDDEN: i32 = 30022;
const FRAMEWORK: i32 = 30024;
const CAN_PRESS: i32 = 30031;
const CAN_COME: i32 = 30035;
const CAN_TOGGLE: i32 = 30041;
const CAN_HOLD: i32 = 30043;
pub const VALUE: i32 = 30045;
pub(crate) const READONLY: i32 = 30046;
const EXPANDED: i32 = 30070;
pub const SELECTED: i32 = 30079;
const TOGGLE: i32 = 30086;
pub const DESCRIPTION: i32 = 30159;

// What can be done with it.
pub const PRESS: i32 = 10000;
pub const SELECT: i32 = 10010;
const WORDS: i32 = 10014;
const COME: i32 = 10017;

/// Fields in which somebody types.
pub const FIELDS: &[&str] = &["AXTextArea", "AXTextField", "AXComboBox"];
/// Milliseconds that an app has for one answer. Without a limit a silent one holds up a call for twenty seconds.
const ANSWER: u32 = 2500;

pub struct Session {
    engine: IUIAutomation2,
    pub root: Element,
}

fn engine() -> Seen<IUIAutomation2> {
    thread_local! {
        static ONE: RefCell<Option<IUIAutomation2>> = const { RefCell::new(None) };
    }
    ONE.with(|one| {
        if let Some(there) = &*one.borrow() {
            return Ok(there.clone());
        }
        // SAFETY: plain calls for this thread. What they make belongs to it.
        let made: IUIAutomation2 = unsafe {
            _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let made: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            // To get the focus Windows would press an invisible key itself, and that would be taken for the hand of the user
            made.SetAutoSetFocus(false)?;
            made.SetConnectionTimeout(1000)?;
            made.SetTransactionTimeout(ANSWER)?;
            made
        };
        *one.borrow_mut() = Some(made.clone());
        Ok(made)
    })
}

/// None instead of an error when there simply is nothing.
pub(crate) fn there<T>(result: windows::core::Result<T>) -> Seen<Option<T>> {
    match result {
        Ok(one) => Ok(Some(one)),
        Err(error) if error.code().is_ok() => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn session(hwnd: isize) -> Seen<Session> {
    let engine = engine()?;
    // SAFETY: a plain question. A window that is gone gives an error.
    let root = there(unsafe { engine.ElementFromHandle(wins::handle(hwnd)) })?;
    let root = root.ok_or_else(|| Unseen::new("Window unavailable"))?;
    Ok(Session { engine, root })
}

/// Of a window that is still the same one.
fn mine_only(win: &Window) -> Seen<Session> {
    let session = session(win.hwnd)?;
    if mine(&session.root, win)? {
        Ok(session)
    } else {
        Err(Unseen::new("Accessibility identity changed"))
    }
}

// ---- asking one control

/// One answer. `cached`: from what was fetched together with the control.
fn prop(el: &Element, what: i32, cached: bool) -> Seen<VARIANT> {
    let what = UIA_PROPERTY_ID(what);
    // SAFETY: plain questions. The answer is released when it is dropped.
    Ok(unsafe {
        if cached {
            el.GetCachedPropertyValue(what)?
        } else {
            el.GetCurrentPropertyValue(what)?
        }
    })
}

pub fn text(el: &Element, what: i32, cached: bool) -> Seen<Option<String>> {
    let value = prop(el, what, cached)?;
    let most = if what == VALUE { 20000 } else { 200 };
    // SAFETY: the kind says which part of the union is there.
    unsafe {
        let one = &value.Anonymous.Anonymous;
        if one.vt != VT_BSTR {
            return Ok(None);
        }
        let letters: &BSTR = &one.Anonymous.bstrVal;
        // No text at all is something else than an empty one
        let address: *const u16 = std::mem::transmute_copy(letters);
        Ok((!address.is_null())
            .then(|| String::from_utf16_lossy(&letters[..letters.len().min(most)])))
    }
}

/// A text, or "".
pub fn words(el: &Element, what: i32, cached: bool) -> Seen<String> {
    Ok(text(el, what, cached)?.unwrap_or_default())
}

pub fn flag(el: &Element, what: i32, cached: bool) -> Seen<Option<bool>> {
    let value = prop(el, what, cached)?;
    // SAFETY: the kind says which part of the union is there.
    unsafe {
        let one = &value.Anonymous.Anonymous;
        Ok((one.vt == VT_BOOL).then(|| one.Anonymous.boolVal.as_bool()))
    }
}

pub fn number(el: &Element, what: i32, cached: bool) -> Seen<Option<i32>> {
    let value = prop(el, what, cached)?;
    // SAFETY: the kind says which part of the union is there.
    unsafe {
        let one = &value.Anonymous.Anonymous;
        Ok((one.vt == VT_I4).then_some(one.Anonymous.lVal))
    }
}

pub(crate) fn fraction(el: &Element, what: i32) -> Seen<Option<f64>> {
    let value = prop(el, what, false)?;
    // SAFETY: the kind says which part of the union is there.
    unsafe {
        let one = &value.Anonymous.Anonymous;
        Ok((one.vt == VT_R8).then_some(one.Anonymous.dblVal))
    }
}

/// left, top, width, height. None when it has no place.
pub fn place(el: &Element, cached: bool) -> Seen<Option<Rect>> {
    let value = prop(el, PLACE, cached)?;
    // SAFETY: the kind says which part of the union is there. The list is held while its four numbers are read.
    unsafe {
        let one = &value.Anonymous.Anonymous;
        if one.vt.0 != VT_ARRAY.0 | VT_R8.0 {
            return Ok(None);
        }
        let array = one.Anonymous.parray;
        let (low, high) = (SafeArrayGetLBound(array, 1)?, SafeArrayGetUBound(array, 1)?);
        if high - low != 3 {
            return Ok(None);
        }
        let mut raw = std::ptr::null_mut();
        SafeArrayAccessData(array, &mut raw)?;
        let four = std::ptr::read_unaligned(raw.cast::<[f64; 4]>());
        _ = SafeArrayUnaccessData(array);
        Ok(Some(four.map(|one| one.round_ties_even() as i32)))
    }
}

/// The marks by which an app knows its controls apart.
pub(crate) fn marks(el: &Element) -> Seen<Vec<i32>> {
    // SAFETY: a plain question. The list belongs to us: its numbers are copied while it is held, and then it is given back.
    unsafe {
        let array = el.GetRuntimeId()?;
        if array.is_null() {
            return Ok(vec![]);
        }
        let copied = (|| {
            let (low, high) = (SafeArrayGetLBound(array, 1)?, SafeArrayGetUBound(array, 1)?);
            let many = usize::try_from(high - low + 1).unwrap_or(0).min(128);
            let mut raw = std::ptr::null_mut();
            SafeArrayAccessData(array, &mut raw)?;
            let all = std::slice::from_raw_parts(raw.cast::<i32>(), many).to_vec();
            _ = SafeArrayUnaccessData(array);
            Ok::<_, windows::core::Error>(all)
        })();
        _ = SafeArrayDestroy(array);
        Ok(copied.unwrap_or_default())
    }
}

fn seen(rect: Option<Rect>) -> Option<Rect> {
    rect.filter(|r| r[2] > 0 && r[3] > 0)
}

pub fn kind(el: &Element) -> Seen<i32> {
    Ok(number(el, KIND, false)?.unwrap_or(0))
}

/// It says plainly that it is no password field.
pub(crate) fn open(el: &Element) -> Seen<bool> {
    Ok(flag(el, SECRET, false)? == Some(false))
}

pub(crate) fn process(el: &Element) -> Seen<u32> {
    Ok(number(el, PROCESS, false)?.unwrap_or(0) as u32)
}

/// One line without blanks to spare.
fn line(text: &str) -> String {
    text.squash()
}

fn mine(el: &Element, win: &Window) -> Seen<bool> {
    let pid = process(el)?;
    // The old command line is drawn by another program than the one that runs in it
    Ok(pid == win.pid
        || wins::class(win.hwnd) == "ConsoleWindowClass"
            && ["conhost.exe", "openconsole.exe"].contains(&&*wins::exe_of(pid)))
}

/// The control belongs to the app of this window. Many apps show a web page of a second process inside their window.
pub fn within(el: &Element, win: &Window) -> Seen<bool> {
    Ok(mine(el, win)?
        || wins::exe_of(process(el)?) == "msedgewebview2.exe" && wins::front() == win.hwnd)
}

/// Use what the app offers for a control. False when it does not offer that.
fn does<T: Interface>(
    el: &Element,
    way: i32,
    act: impl FnOnce(&T) -> windows::core::Result<()>,
) -> Seen<bool> {
    // SAFETY: a plain question.
    let Some(one) = there(unsafe { el.GetCurrentPattern(UIA_PATTERN_ID(way)) })? else {
        return Ok(false);
    };
    act(&one.cast::<T>()?)?;
    Ok(true)
}

/// Press it, as the Enter key does.
pub fn invoke(el: &Element) -> Seen<bool> {
    does::<IUIAutomationInvokePattern>(el, PRESS, |one| unsafe { one.Invoke() })
}

/// Choose it: a tab, a line of a list.
pub fn choose(el: &Element) -> Seen<bool> {
    does::<IUIAutomationSelectionItemPattern>(el, SELECT, |one| unsafe { one.Select() })
}

fn come(el: &Element) -> Seen<bool> {
    does::<IUIAutomationScrollItemPattern>(el, COME, |one| unsafe { one.ScrollIntoView() })
}

impl Session {
    pub fn condition(&self, what: i32, value: impl Into<VARIANT>) -> Seen<IUIAutomationCondition> {
        // SAFETY: Windows keeps its own copy of the value.
        Ok(unsafe {
            self.engine
                .CreatePropertyCondition(UIA_PROPERTY_ID(what), &value.into())?
        })
    }

    fn both(
        &self,
        a: &IUIAutomationCondition,
        b: &IUIAutomationCondition,
    ) -> Seen<IUIAutomationCondition> {
        // SAFETY: a plain call.
        Ok(unsafe { self.engine.CreateAndCondition(a, b)? })
    }

    pub(crate) fn either(
        &self,
        a: &IUIAutomationCondition,
        b: &IUIAutomationCondition,
    ) -> Seen<IUIAutomationCondition> {
        // SAFETY: a plain call.
        Ok(unsafe { self.engine.CreateOrCondition(a, b)? })
    }

    /// Everything below the window that fits, at most so many. `fetch`: what is asked of each of them in the same call.
    fn all(&self, fits: &IUIAutomationCondition, fetch: &[i32], most: i32) -> Seen<Vec<Element>> {
        self.scan(TreeScope_Descendants, fits, fetch, most)
    }

    pub(crate) fn scan(
        &self,
        scope: TreeScope,
        fits: &IUIAutomationCondition,
        fetch: &[i32],
        most: i32,
    ) -> Seen<Vec<Element>> {
        // SAFETY: plain calls. Everything they give counts its own uses.
        unsafe {
            let found = if fetch.is_empty() {
                there(self.root.FindAll(scope, fits))?
            } else {
                let cache = self.engine.CreateCacheRequest()?;
                for one in fetch {
                    cache.AddProperty(UIA_PROPERTY_ID(*one))?;
                }
                there(self.root.FindAllBuildCache(scope, fits, &cache))?
            };
            let Some(found) = found else {
                return Ok(Vec::new());
            };
            let many = found.Length()?.min(most);
            let mut all = Vec::with_capacity(many.max(0) as usize);
            for n in 0..many {
                all.push(found.GetElement(n)?);
            }
            Ok(all)
        }
    }

    pub(crate) fn walker(&self) -> Seen<IUIAutomationTreeWalker> {
        // SAFETY: a plain call.
        Ok(unsafe { self.engine.ControlViewWalker()? })
    }

    /// From control to control, also through those that are only there for the app itself.
    pub(crate) fn raw_walker(&self) -> Seen<IUIAutomationTreeWalker> {
        // SAFETY: a plain call.
        Ok(unsafe { self.engine.RawViewWalker()? })
    }

    pub(crate) fn focused(&self) -> Seen<Option<Element>> {
        // SAFETY: a plain question.
        there(unsafe { self.engine.GetFocusedElement() })
    }

    /// The parts of a control, one after the other.
    fn parts(&self, of: &Element) -> Seen<Vec<Element>> {
        let mut all = Vec::new();
        // SAFETY: plain calls.
        unsafe {
            let walker = self.walker()?;
            let mut next = there(walker.GetFirstChildElement(of))?;
            while let Some(one) = next {
                next = there(walker.GetNextSiblingElement(&one))?;
                all.push(one);
            }
        }
        Ok(all)
    }
}

// ---- the whole window at once

const BASIC: [i32; 7] = [NAME, PLACE, KIND, ENABLED, SECRET, SELECTED, PROCESS];
const STATES: [i32; 8] = [
    VALUE, CAN_TOGGLE, TOGGLE, FOCUSED, EXPANDED, READONLY, HELP, ID,
];

/// Name, kind and place of every control on the screen, read in one call from the app. The app leaves out itself what is scrolled away. A
/// password field comes without its name.
///
/// `states`: also what a control holds, and whether it is on, open or has the cursor. Then the app leaves out password fields as well, so
/// nothing in them is ever read.
pub fn on_screen(win: &Window, states: bool) -> Seen<Vec<Row>> {
    let session = mine_only(win)?;
    let mut fits = session.condition(HIDDEN, false)?;
    let mut fetch = BASIC.to_vec();
    if states {
        fits = session.both(&fits, &session.condition(SECRET, false)?)?;
        fetch.extend(STATES);
    }
    let mut rows = Vec::new();
    for el in session.all(&fits, &fetch, 6000)? {
        let Some(rect) = seen(place(&el, true)?) else {
            continue;
        };
        let secret = flag(&el, SECRET, true)? != Some(false);
        let mut row = Row {
            title: if secret {
                String::new()
            } else {
                words(&el, NAME, true)?
            },
            kind: number(&el, KIND, true)?.unwrap_or(0),
            rect,
            enabled: flag(&el, ENABLED, true)? == Some(true) && !secret,
            selected: flag(&el, SELECTED, true)? == Some(true),
            ..Row::default()
        };
        if states && !secret {
            row.value = text(&el, VALUE, true)?;
            row.togglable = flag(&el, CAN_TOGGLE, true)? == Some(true);
            row.toggle = number(&el, TOGGLE, true)?;
            row.focused = flag(&el, FOCUSED, true)? == Some(true);
            row.expanded = number(&el, EXPANDED, true)?;
            row.readonly = flag(&el, READONLY, true)? == Some(true);
            row.help = words(&el, HELP, true)?;
            row.id = words(&el, ID, true)?;
        }
        rows.push(row);
    }
    Ok(rows)
}

/// Name and address of every link of the page in a browser, in reading order, also of those that are scrolled away.
pub fn links(win: &Window) -> Seen<Vec<(String, String)>> {
    let session = mine_only(win)?;
    let fits = session.condition(KIND, LINK)?;
    let mut out = Vec::new();
    for el in session.all(&fits, &[NAME, VALUE], 4000)? {
        let (name, address) = (words(&el, NAME, true)?, words(&el, VALUE, true)?);
        if !name.bare().is_empty() && address.starts_with("https://") {
            out.push((line(&name), address));
        }
    }
    Ok(out)
}

/// The names of all controls of this kind, also of those that are scrolled away: a long list shows only a few of its choices.
pub fn names(win: &Window, kind: i32) -> Seen<Vec<String>> {
    let session = mine_only(win)?;
    let fits = session.condition(KIND, kind)?;
    let mut out = Vec::new();
    for el in session.all(&fits, &[NAME], 4000)? {
        let name = line(&words(&el, NAME, true)?);
        if !name.is_empty() {
            out.push(name);
        }
    }
    Ok(out)
}

// ---- one control itself, and not a place on the screen

/// Do something with the control of this kind and name that is nearest to `rect`. Gives whether it could be done.
fn itself(
    win: &Window,
    kind: i32,
    title: &str,
    rect: Rect,
    act: impl FnOnce(&Element) -> Seen<bool>,
) -> Seen<bool> {
    let session = mine_only(win)?;
    let fits = session.condition(KIND, kind)?;
    let mut best: Option<(i32, Element)> = None;
    for el in session.all(&fits, &[NAME, PLACE, ENABLED], 4000)? {
        if line(&words(&el, NAME, true)?) != title || flag(&el, ENABLED, true)? != Some(true) {
            continue;
        }
        let Some(there) = place(&el, true)? else {
            continue;
        };
        let far = (there[0] - rect[0]).abs().max((there[1] - rect[1]).abs());
        if best.as_ref().is_none_or(|one| far < one.0) {
            best = Some((far, el));
        }
    }
    best.map_or(Ok(false), |(_, el)| act(&el))
}

/// Press a control itself, whatever lies over it and wherever it has moved to. False when it is not there or cannot do that.
pub fn press(win: &Window, kind: i32, title: &str, rect: Rect) -> Seen<bool> {
    itself(win, kind, title, rect, |el| {
        if kind == COMBO {
            let opened = number(el, EXPANDED, false)?.is_some_and(|state| state == 1 || state == 2);
            // SAFETY: this is the expand/collapse pattern of the same enabled control.
            if does::<IUIAutomationExpandCollapsePattern>(
                el,
                UIA_ExpandCollapsePatternId.0,
                |one| unsafe { if opened { one.Collapse() } else { one.Expand() } },
            )? {
                return Ok(true);
            }
        }
        if kind == OPTION && choose(el)? {
            return Ok(true);
        }
        invoke(el)
    })
}

/// Follow a link of a page itself.
pub fn follow(win: &Window, title: &str, rect: Rect) -> Seen<bool> {
    press(win, LINK, title, rect)
}

/// Scroll until this control can be seen, also inside of a small list.
pub fn into_view(win: &Window, kind: i32, title: &str, rect: Rect) -> Seen<bool> {
    itself(win, kind, title, rect, come)
}

/// What a click at this place would reach: title, kind and place. A banner of the page can lie over a control.
pub fn at(win: &Window, x: i32, y: i32) -> Seen<Option<Row>> {
    let session = session(win.hwnd)?;
    // SAFETY: a plain question.
    let Some(el) = there(unsafe { session.engine.ElementFromPoint(POINT { x, y }) })? else {
        return Ok(None);
    };
    if !within(&el, win)? || !open(&el)? {
        return Ok(None);
    }
    Ok(Some(Row {
        title: words(&el, NAME, false)?,
        kind: kind(&el)?,
        rect: place(&el, false)?.unwrap_or([0; 4]),
        ..Row::default()
    }))
}

// ---- texts

pub(crate) fn text_pattern(el: &Element) -> Seen<Option<IUIAutomationTextPattern>> {
    // SAFETY: a plain question.
    match there(unsafe { el.GetCurrentPattern(UIA_PATTERN_ID(WORDS)) })? {
        Some(one) => Ok(Some(one.cast()?)),
        None => Ok(None),
    }
}

fn unix(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The text of one control through its text pattern, or None when it has none.
fn document(el: &Element, limit: i32) -> Seen<Option<String>> {
    let Some(pattern) = text_pattern(el)? else {
        return Ok(None);
    };
    // SAFETY: plain calls.
    let raw = unsafe { pattern.DocumentRange()?.GetText(limit)? };
    let text = raw.to_string().replace('\u{fffc}', " ");
    Ok(Some(unix(&text)))
}

/// Whether this is the part of a terminal in which commands are typed: Windows Terminal, or the old console. It takes the keyboard, and it is no
/// field.
fn pane(el: &Element) -> Seen<bool> {
    Ok(text(el, CLASS, false)?.as_deref() == Some("TermControl")
        || text(el, ID, false)?.as_deref() == Some("Text Area") && kind(el)? == DOC)
}

/// The text of a control as far as it can be seen right now, without what has scrolled away.
fn text_in_view(el: &Element) -> Seen<String> {
    let Some(pattern) = text_pattern(el)? else {
        return Ok(String::new());
    };
    let mut out = Vec::new();
    // SAFETY: plain calls.
    unsafe {
        let ranges = pattern.GetVisibleRanges()?;
        for n in 0..ranges.Length()?.min(200) {
            let raw = ranges.GetElement(n)?.GetText(20000)?;
            if !raw.is_empty() {
                out.push(raw.to_string());
            }
        }
    }
    Ok(unix(&out.join("\n")))
}

/// Of a terminal: its place, and the text that stands there now. With several side by side the one with the keyboard, else the largest.
pub fn console(win: &Window) -> Seen<Option<(Rect, String)>> {
    let session = mine_only(win)?;
    let mut panes: Vec<((bool, i64), Rect, String)> = Vec::new();
    for one in [TEXT, DOC] {
        let fits = session.condition(KIND, one)?;
        for el in session.all(&fits, &[], 300)? {
            if !pane(&el)? {
                continue;
            }
            let Some(rect) = seen(place(&el, false)?) else {
                continue;
            };
            if flag(&el, HIDDEN, false)? != Some(true) {
                let has = flag(&el, FOCUSED, false)? == Some(true);
                let size = rect[2] as i64 * rect[3] as i64;
                panes.push(((has, size), rect, text_in_view(&el)?));
            }
        }
        if !panes.is_empty() {
            // The first one of several that are alike
            let best = panes.into_iter().rev().max_by_key(|one| one.0);
            return Ok(best.map(|(_, rect, text)| (rect, text)));
        }
    }
    Ok(None)
}

/// The field with the cursor: what kind it is, and its text. None without one, for a password, or in another app.
pub fn focused_text(win: &Window) -> Seen<Option<(&'static str, String)>> {
    let session = session(win.hwnd)?;
    let Some(field) = session.focused()? else {
        return Ok(None);
    };
    if !within(&field, win)? || !open(&field)? {
        return Ok(None);
    }
    let role = role(kind(&field)?).unwrap_or("other");
    if !FIELDS.contains(&role) || flag(&field, ENABLED, false)? != Some(true) {
        return Ok(None);
    }
    let text = match document(&field, 20000)? {
        Some(text) => text,
        None => words(&field, VALUE, false)?,
    };
    Ok(Some((role, text)))
}

/// Only what kind of control has the keyboard: "protected" for a password. What it holds is not asked.
pub fn focus_info(win: &Window) -> Seen<Option<&'static str>> {
    let session = session(win.hwnd)?;
    let Some(field) = session.focused()? else {
        return Ok(None);
    };
    if process(&field)? != win.pid {
        return Ok(None);
    }
    if !open(&field)? {
        return Ok(Some("protected"));
    }
    Ok(Some(role(kind(&field)?).unwrap_or("other")))
}

/// What the keyboard goes to: "field", "cell", "line" of a terminal, "button" or "secret", and its name. Both "" when it is nothing in
/// particular.
pub fn focus_name(win: &Window) -> Seen<(&'static str, String)> {
    let nothing = ("", String::new());
    let session = session(win.hwnd)?;
    let Some(el) = session.focused()? else {
        return Ok(nothing);
    };
    if !within(&el, win)? {
        return Ok(nothing);
    }
    if !open(&el)? {
        return Ok(("secret", String::new()));
    }
    if pane(&el)? {
        return Ok(("line", "the command line".into()));
    }
    let (kind, name) = (kind(&el)?, line(&words(&el, NAME, false)?));
    let page =
        kind == DOC && (wins::class(win.hwnd) == "Chrome_WidgetWin_1" || process(&el)? != win.pid);
    if [50032, 50033].contains(&kind) || page {
        return Ok(nothing); // a window or a whole web page
    }
    if role(kind).is_some_and(|one| FIELDS.contains(&one)) {
        if !name.is_empty() {
            return Ok(("field", name));
        }
        // A field without a name says by its hint, or by its name in the code, what belongs into it
        let mut hint = words(&el, HELP, false)?;
        if hint.is_empty() {
            let id = words(&el, ID, false)?;
            hint = re!(r"(?<=[a-z])(?=[A-Z])|[_.-]+").sub(" ", &id);
        }
        return Ok(("field", line(&hint).head(80).to_owned()));
    }
    let cell = kind == CELL && flag(&el, CAN_HOLD, false)? == Some(true);
    Ok((if cell { "cell" } else { "button" }, name))
}

/// Look for words in the text of one control, and do something with the place. False when they are not there.
fn find_in(
    el: &Element,
    words: &str,
    act: impl FnOnce(&IUIAutomationTextRange) -> windows::core::Result<()>,
) -> Seen<bool> {
    let Some(pattern) = text_pattern(el)? else {
        return Ok(false);
    };
    // SAFETY: plain calls.
    unsafe {
        let whole = pattern.DocumentRange()?;
        let Some(found) = there(whole.FindText(&BSTR::from(words), false, true))? else {
            return Ok(false);
        };
        act(&found)?;
    }
    Ok(true)
}

/// Select these words in the text with the cursor, as a person does with the mouse.
pub fn mark(win: &Window, words: &str) -> Seen<bool> {
    let session = session(win.hwnd)?;
    let Some(el) = session.focused()? else {
        return Ok(false);
    };
    if !within(&el, win)? || !open(&el)? {
        return Ok(false);
    }
    let mut tried: Vec<&str> = Vec::new();
    for part in [words, words.bare(), words.strip(" .,!?\"'")] {
        if part.is_empty() || tried.contains(&part) {
            continue;
        }
        tried.push(part);
        // SAFETY: plain calls.
        if find_in(&el, part, |found| unsafe {
            found.Select()?;
            found.ScrollIntoView(false) // and bring them into view
        })? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// How well a name fits what is looked for. 0: not at all.
fn fit(want: &str, have: &str) -> f64 {
    if have == want {
        return 4.0;
    }
    if have.starts_with(want) {
        return 3.0;
    }
    if have.contains(want) {
        return 2.0;
    }
    let mut asked: Vec<&str> = want.split(' ').collect();
    asked.sort_unstable();
    asked.dedup();
    let there = asked
        .iter()
        .filter(|one| have.split(' ').any(|word| word == **one))
        .count();
    let share = there as f64 / asked.len() as f64;
    if share >= 0.75 { share } else { 0.0 }
}

fn plain(text: &str) -> String {
    re!(r"[\W_]+").sub(" ", &text.casefold()).squash()
}

/// Scroll to the control or the text that says these words, also when it is far down the page. Gives its name, or "".
pub fn reveal(win: &Window, wanted: &str) -> Seen<String> {
    let want = plain(wanted);
    if want.is_empty() {
        return Ok(want);
    }
    let session = session(win.hwnd)?;
    let fits = session.condition(SECRET, false)?;
    let mut best: Option<((f64, i64), Element, String)> = None;
    for el in session.all(&fits, &[NAME, KIND, PLACE, HIDDEN, CAN_COME], 4000)? {
        let title = words(&el, NAME, true)?;
        let have = plain(&title);
        if have.is_empty()
            || [50032, 50033, DOC].contains(&number(&el, KIND, true)?.unwrap_or(0))
            || flag(&el, CAN_COME, true)? != Some(true)
        {
            continue;
        }
        let rank = (fit(&want, &have), -(have.size() as i64));
        if rank.0 > 0.0 && best.as_ref().is_none_or(|one| rank > one.0) {
            best = Some((rank, el, title));
        }
    }
    if let Some((_, el, title)) = best
        && come(&el)?
    {
        return Ok(title);
    }
    // A plain text has no parts with names. Look into the text itself
    for kind in [DOC, EDIT] {
        let fits = session.condition(KIND, kind)?;
        // SAFETY: a plain question.
        let found = there(unsafe { session.root.FindFirst(TreeScope_Descendants, &fits) })?;
        if let Some(el) = found
            && open(&el)?
            // SAFETY: a plain call.
            && find_in(&el, wanted, |part| unsafe { part.ScrollIntoView(true) })?
        {
            return Ok(wanted.to_owned());
        }
    }
    Ok(String::new())
}

/// The page or document in a window as plain text, from the app itself: so many letters of it at most. Of a terminal what can be seen of it.
/// "" when it offers none.
pub fn page_text(win: &Window, most: i32) -> Seen<String> {
    let text = page(win, most)?;
    if !text.is_empty() {
        return Ok(text);
    }
    Ok(console(win)?.map_or(String::new(), |one| one.1))
}

/// Some apps put one document into another of the same size, and only the inner one has the text.
fn page(win: &Window, limit: i32) -> Seen<String> {
    let session = mine_only(win)?;
    let fits = session.condition(KIND, DOC)?;
    let mut shown = Vec::new();
    for el in session.all(&fits, &[], 60)? {
        let Some(rect) = place(&el, false)? else {
            continue;
        };
        let size = rect[2] as i64 * rect[3] as i64;
        if size > 0 && flag(&el, HIDDEN, false)? == Some(false) && open(&el)? {
            shown.push((size, el));
        }
    }
    shown.sort_by_key(|one| -one.0);
    for (_, el) in shown {
        let text = document(&el, limit)?.unwrap_or_default();
        if !text.bare().is_empty() {
            return Ok(text);
        }
    }
    Ok(String::new())
}

// ---- passwords

/// Where the password fields of a window are. The app is asked only for those, and never for what is in them.
pub fn masks(win: &Window) -> Seen<Vec<Rect>> {
    let session = mine_only(win)?;
    let fits = session.condition(SECRET, true)?;
    let found = session.scan(TreeScope_Subtree, &fits, &[], i32::MAX)?;
    if found.len() > 128 {
        return Err(Unseen::new("Too many secure fields"));
    }
    let mut out = Vec::new();
    for field in found {
        if flag(&field, HIDDEN, false)? == Some(true) {
            continue;
        }
        let rect = seen(place(&field, false)?);
        out.push(rect.ok_or_else(|| Unseen::new("Secure field bounds unavailable"))?);
    }
    Ok(out)
}

/// The password fields of a window: their name and place, whether the cursor is in one, and whether something is in it (None: this app does not
/// say so). What that is, is never handed on: only its being there is looked at.
pub fn sealed(win: &Window) -> Seen<Vec<Row>> {
    let session = mine_only(win)?;
    let fits = session.condition(SECRET, true)?;
    let mut found = Vec::new();
    for el in session.all(&fits, &[], 32)? {
        if flag(&el, HIDDEN, false)? == Some(true) {
            continue;
        }
        let Some(rect) = seen(place(&el, false)?) else {
            continue;
        };
        let filled = if text(&el, VALUE, false)?.is_some_and(|one| !one.is_empty()) {
            Some(true)
        } else {
            let made_with = words(&el, FRAMEWORK, false)?;
            ["Chrome", "Gecko"].contains(&&*made_with).then_some(false)
        };
        found.push(Row {
            title: line(&words(&el, NAME, false)?).head(80).to_owned(),
            kind: EDIT,
            rect,
            enabled: flag(&el, ENABLED, false)? == Some(true),
            focused: flag(&el, FOCUSED, false)? == Some(true),
            value: Some(String::new()),
            sealed: true,
            filled,
            ..Row::default()
        });
    }
    Ok(found)
}

/// Put the cursor into the password field of this window, when it shows exactly one. Gives whether that is so.
pub fn enter_sealed(win: &Window) -> Seen<bool> {
    let session = session(win.hwnd)?;
    let fits = session.condition(SECRET, true)?;
    let mut there = Vec::new();
    for el in session.all(&fits, &[], 32)? {
        if seen(place(&el, false)?).is_some()
            && flag(&el, HIDDEN, false)? != Some(true)
            && flag(&el, ENABLED, false)? != Some(false)
        {
            there.push(el);
        }
    }
    let [one] = &there[..] else { return Ok(false) };
    // SAFETY: a plain call.
    unsafe { one.SetFocus()? };
    Ok(true)
}

// ---- tabs

/// Close tabs of a browser by the button that each of them has: no menu, no pointer, and none of them comes to the front first. `gone`: whether
/// the one with this title is to go. `guard` is asked before each of them. Gives how many were told to go.
pub fn close_tabs(
    win: &Window,
    gone: &mut dyn FnMut(&str) -> bool,
    guard: &mut dyn FnMut() -> bool,
) -> Seen<usize> {
    let session = mine_only(win)?;
    let fits = session.condition(KIND, xenode_mind::rows::TAB)?;
    let mut buttons = Vec::new();
    for tab in session.all(&fits, &[], 300)? {
        if !gone(&words(&tab, NAME, false)?) {
            continue;
        }
        // The one at its right end. A tab with sound has another one to mute it
        let mut best: Option<(i32, Element)> = None;
        for part in session.parts(&tab)? {
            if kind(&part)? != BUTTON || flag(&part, CAN_PRESS, false)? != Some(true) {
                continue;
            }
            if let Some(rect) = place(&part, false)?
                && best.as_ref().is_none_or(|one| rect[0] > one.0)
            {
                best = Some((rect[0], part));
            }
        }
        buttons.extend(best.map(|one| one.1));
    }
    let mut pressed = 0;
    for one in buttons {
        if !guard() {
            return Err(Unseen::new("stopped"));
        }
        // One that cannot be pressed is gone already
        pressed += usize::from(invoke(&one).unwrap_or(false));
    }
    Ok(pressed)
}

// ---- from control to control

/// One control that was met on the way through a window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub role: &'static str,
    pub title: String,
    pub rect: Rect,
    pub enabled: bool,
    pub id: String,
    pub help: String,
    /// What it lies in, when it has no name itself.
    pub ancestor: String,
    /// "document", "menu", "dialog" or "".
    pub layer: &'static str,
    /// In a dialog: name and id of the line that it stands in.
    pub row: Option<(String, String)>,
}

impl Entry {
    /// Whether it is still the same one, at the same place.
    pub fn same(&self, other: &Entry) -> bool {
        self.role == other.role
            && self.title == other.title
            && self.id == other.id
            && self.enabled == other.enabled
            && self.ancestor == other.ancestor
            && self.layer == other.layer
            && self.row == other.row
            && (0..4).all(|n| (self.rect[n] - other.rect[n]).abs() <= 1)
    }
}

/// How a window is gone through.
#[derive(Clone, Copy, Debug)]
pub struct Walk {
    pub seconds: f64,
    /// Whether it matters what belongs to the page itself.
    pub documents: bool,
    /// Only what lies around the page: the tabs and the bars of a browser.
    pub frame_only: bool,
}

impl Default for Walk {
    fn default() -> Walk {
        Walk {
            seconds: 1.25,
            documents: true,
            frame_only: false,
        }
    }
}

struct Way<'a> {
    how: Walk,
    end: Instant,
    pid: u32,
    count: usize,
    walker: IUIAutomationTreeWalker,
    visit: &'a mut dyn FnMut(&mut Entry, &Element) -> Seen<bool>,
    entries: Vec<Entry>,
}

#[derive(Clone, Default)]
struct Place {
    ancestor: String,
    layer: &'static str,
    row: Option<(String, String)>,
}

impl Way<'_> {
    /// True when somebody has found what they were looking for.
    fn walk(&mut self, el: &Element, depth: usize, mut at: Place) -> Seen<bool> {
        self.count += 1;
        if self.count > 1600 || depth > 45 || Instant::now() > self.end {
            return Err(Unseen::new("Accessibility scan incomplete"));
        }
        if process(el)? != self.pid {
            if depth == 0 {
                return Err(Unseen::new("Window identity changed"));
            }
            return Ok(false);
        }
        if flag(el, HIDDEN, false)? == Some(true) {
            return Ok(false);
        }
        if !open(el)? {
            return seen(place(el, false)?)
                .map(|_| false)
                .ok_or_else(|| Unseen::new("Unknown secure field bounds"));
        }
        let kind = kind(el)?;
        if self.how.frame_only && kind == DOC {
            return Ok(false);
        }
        if self.how.documents && kind == DOC && at.layer.is_empty() {
            at.layer = "document";
        }
        if [50009, 50010].contains(&kind) {
            at.layer = "menu";
        } else if depth > 0 && kind == 50032 {
            at.layer = "dialog";
        }
        let name = words(el, NAME, false)?;
        if let Some(role) = role(kind)
            && let Some(rect) = seen(place(el, false)?)
        {
            let mut entry = Entry {
                role,
                title: name.clone(),
                rect,
                enabled: flag(el, ENABLED, false)? == Some(true),
                id: words(el, ID, false)?,
                help: words(el, HELP, false)?,
                ancestor: if name.is_empty() {
                    at.ancestor.clone()
                } else {
                    String::new()
                },
                layer: at.layer,
                row: None,
            };
            if self.how.documents && at.layer == "dialog" {
                if role == "AXRow" {
                    at.row = Some((name.clone(), entry.id.clone()));
                }
                entry.row = at.row.clone();
            }
            if (self.visit)(&mut entry, el)? {
                return Ok(true);
            }
            self.entries.push(entry);
        }
        if !name.is_empty() {
            at.ancestor = name;
        }
        // SAFETY: plain questions.
        let mut next = there(unsafe { self.walker.GetFirstChildElement(el) })?;
        while let Some(one) = next {
            if self.walk(&one, depth + 1, at.clone())? {
                return Ok(true);
            }
            // SAFETY: a plain question.
            next = there(unsafe { self.walker.GetNextSiblingElement(&one) })?;
        }
        Ok(false)
    }
}

/// Go through a window, control by control, within limits. `visit` is told of each one, and gives true when it has found what it was looking for.
/// Gives all that were met before that, and whether it was found. What lies below a password field is not even asked for its name.
pub fn inspect(
    win: &Window,
    how: Walk,
    visit: &mut dyn FnMut(&mut Entry, &Element) -> Seen<bool>,
) -> Seen<(Vec<Entry>, bool)> {
    let session = session(win.hwnd)?;
    let walker = session.walker()?;
    let mut way = Way {
        how,
        end: Instant::now() + Duration::from_secs_f64(how.seconds),
        pid: win.pid,
        count: 0,
        walker,
        visit,
        entries: Vec::new(),
    };
    let found = way.walk(&session.root, 0, Place::default())?;
    Ok((way.entries, found))
}

/// Press one button, link or line of a menu that was found before, after a look whether it is still the same one. Gives what came of it: "ok",
/// or why not.
pub fn press_again(
    win: &Window,
    expected: &Entry,
    how: Walk,
    guard: &dyn Fn() -> bool,
) -> Seen<&'static str> {
    let mut outcome = "stale_target";
    if guard() {
        inspect(win, how, &mut |entry, el| {
            if !expected.same(entry) {
                return Ok(false);
            }
            if !entry.enabled || !guard() || !open(el)? {
                outcome = "refused: protected or changed target";
                return Ok(true);
            }
            outcome = "pointer";
            if ["AXButton", "AXLink", "AXMenuItem"].contains(&entry.role) {
                let mut refused = false;
                let pressed = does::<IUIAutomationInvokePattern>(el, PRESS, |one| {
                    if guard() {
                        // SAFETY: a plain call.
                        unsafe { one.Invoke() }
                    } else {
                        refused = true;
                        Ok(())
                    }
                })?;
                outcome = match (pressed, refused) {
                    (true, false) => "ok",
                    (true, true) => "stale_target",
                    _ => "pointer",
                };
            }
            Ok(true)
        })?;
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows itself would wait twenty seconds for an app that does not answer.
    #[test]
    fn nobody_waits_twenty_seconds_for_an_app() {
        let engine = engine().expect("UI Automation is a part of Windows");
        // SAFETY: plain calls for this thread.
        let (one, all) = unsafe { (engine.ConnectionTimeout(), engine.TransactionTimeout()) };
        assert!(one.expect("a number") <= 3000 && all.expect("a number") <= 3000);
    }
}
