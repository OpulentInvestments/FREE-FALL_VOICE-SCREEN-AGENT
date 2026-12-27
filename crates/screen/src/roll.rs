//! Scrolling a window through its app itself, without the pointer: the page moves, and it says how far down it is.

use crate::{
    Seen, Unseen,
    tree::{self, Element},
};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};
use windows::Win32::UI::Accessibility::*;
use xenode_mind::{rows::DOC, window::Window};

const PROCESS: i32 = 30002;
const CAN_SCROLL: i32 = 30034;
const HOW_FAR: i32 = 30055;
const DOWN: i32 = 30058;
const SCROLL: i32 = 10004;
/// Browsers build the list of their page only after somebody has asked for it.
const LAZY: &[&str] = &["msedge.exe", "chrome.exe", "brave.exe", "firefox.exe"];

type Told = (Option<bool>, String);

/// Scroll the main part of a window. `inner`: the program that is inside of the frame of a Windows app. `guard` is asked right before.
/// Gives whether it moved, and what to say about it. None: it cannot be scrolled in this way.
pub fn scroll(
    win: &Window,
    inner: Option<u32>,
    way: &str,
    amount: &str,
    guard: &mut dyn FnMut() -> bool,
) -> Told {
    let patience = if LAZY.contains(&&*win.exe) { 1.5 } else { 0.0 };
    let end = Instant::now() + Duration::from_secs_f64(patience);
    loop {
        match largest(win, inner) {
            Ok(Some(el)) => {
                return part(&el, way == "down", amount, guard)
                    .unwrap_or_else(|_| (None, "accessibility unavailable".into()));
            }
            Ok(None) if Instant::now() < end && guard() => sleep(Duration::from_millis(100)),
            Ok(None) => return (None, "no scrollable area".into()),
            Err(_) => return (None, "accessibility unavailable".into()),
        }
    }
}

struct Search {
    pids: Vec<u32>,
    end: Instant,
    count: usize,
    walker: IUIAutomationTreeWalker,
    /// (it is a page, how large, itself)
    best: Option<(bool, i64, Element)>,
}

impl Search {
    fn walk(&mut self, el: &Element, depth: usize) -> Seen<()> {
        self.count += 1;
        if self.count > 1500 || depth > 40 || Instant::now() > self.end {
            return Ok(());
        }
        let pid = tree::number(el, PROCESS, false)?.unwrap_or(0) as u32;
        if !self.pids.contains(&pid)
            || tree::flag(el, tree::HIDDEN, false)? == Some(true)
            || !tree::open(el)?
        {
            return Ok(());
        }
        let page = tree::kind(el)? == DOC;
        if tree::flag(el, CAN_SCROLL, false)? == Some(true)
            && tree::flag(el, DOWN, false)? == Some(true)
            && let Some([_, _, wide, high]) = tree::place(el, false)?
            && wide.min(high) > 40
        {
            let size = wide as i64 * high as i64;
            if self
                .best
                .as_ref()
                .is_none_or(|(a, b, _)| (page, size) > (*a, *b))
            {
                self.best = Some((page, size, el.clone()));
            }
            if page {
                return Ok(()); // a page that scrolls as a whole: what is in it is not needed
            }
        }
        // SAFETY: plain questions.
        let mut next = tree::there(unsafe { self.walker.GetFirstChildElement(el) })?;
        while let Some(one) = next {
            self.walk(&one, depth + 1)?;
            // SAFETY: a plain question.
            next = tree::there(unsafe { self.walker.GetNextSiblingElement(&one) })?;
        }
        Ok(())
    }
}

/// What scrolls in this window: a page, else the largest part of it.
fn largest(win: &Window, inner: Option<u32>) -> Seen<Option<Element>> {
    let session = tree::session(win.hwnd)?;
    let mut search = Search {
        pids: [win.pid].into_iter().chain(inner).collect(),
        end: Instant::now() + Duration::from_millis(1200),
        count: 0,
        walker: session.walker()?,
        best: None,
    };
    search.walk(&session.root, 0)?;
    Ok(search.best.map(|one| one.2))
}

fn part(el: &Element, down: bool, amount: &str, guard: &mut dyn FnMut() -> bool) -> Seen<Told> {
    // SAFETY: a plain question.
    let pattern = tree::there(unsafe {
        el.GetCurrentPatternAs::<IUIAutomationScrollPattern>(UIA_PATTERN_ID(SCROLL))
    })?;
    let Some(pattern) = pattern else {
        return Ok((None, "scroll pattern unavailable".into()));
    };
    let before = tree::fraction(el, HOW_FAR)?;
    let goal = if down { 100.0 } else { 0.0 };
    let stopped = || Unseen::new("stopped");
    if amount == "top" || amount == "bottom" {
        if !guard() {
            return Err(stopped());
        }
        let to = if amount == "top" { 0.0 } else { 100.0 };
        // SAFETY: a plain call.
        if unsafe { pattern.SetScrollPercent(-1.0, to) }.is_err() {
            return Ok((None, "scroll failed".into()));
        }
    } else {
        let unit = match (down, amount == "bit") {
            (true, true) => ScrollAmount_SmallIncrement,
            (true, false) => ScrollAmount_LargeIncrement,
            (false, true) => ScrollAmount_SmallDecrement,
            (false, false) => ScrollAmount_LargeDecrement,
        };
        for _ in 0..if amount == "lot" { 3 } else { 1 } {
            if !guard() {
                return Err(stopped());
            }
            // SAFETY: a plain call.
            unsafe { pattern.Scroll(ScrollAmount_NoAmount, unit)? };
        }
    }
    // A page that glides, or a slow one, takes longer than half a second to say where it is
    let mut after = before;
    let end = Instant::now() + Duration::from_millis(1200);
    while Instant::now() < end {
        sleep(Duration::from_millis(60));
        after = tree::fraction(el, HOW_FAR)?;
        if after != before || after.is_some_and(|at| (at - goal).abs() < 0.5) {
            break;
        }
    }
    if let (Some(before), Some(after)) = (before, after)
        && before >= 0.0
        && after >= 0.0
    {
        let moved = (after - before) * if down { 1.0 } else { -1.0 };
        if moved > 0.01 {
            let way = if down { "down" } else { "up" };
            return Ok((
                Some(true),
                format!(
                    "Scrolled {way} (verified, now {:.0}% down).",
                    after.round_ties_even()
                ),
            ));
        }
        if (after - goal).abs() < 0.5 {
            let end = if down { "bottom." } else { "top." };
            return Ok((Some(true), format!("Already at the {end}")));
        }
    }
    Ok((Some(false), "the scroll position did not change".into()))
}
