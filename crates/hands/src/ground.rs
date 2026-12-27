//! One click on a place that is known: the screen is compared before it, the pointer is seen on its way, and whatever lies there now is checked
//! once more. Nothing here asks a model, and no picture leaves the PC.

use crate::{
    Body, Done,
    input::{How, Pace},
};
use xenode_mind::window::Window;
use xenode_screen::{picture::Picture, windows::asks_to_sign_in};

/// What came of a click.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Click {
    pub ok: bool,
    /// Why it was not done, for the log.
    pub why: String,
    /// Only the screen was not as before: it may be tried once more.
    pub stale: bool,
    /// The app whose window lies over that place.
    pub over: String,
}

impl Click {
    pub fn no(why: impl Into<String>) -> Click {
        Click {
            why: why.into(),
            ..Click::default()
        }
    }

    pub fn stale(why: impl Into<String>) -> Click {
        Click {
            stale: true,
            ..Click::no(why)
        }
    }
}

/// How far two pictures are apart around a point, from 0 to 255.
fn apart(a: &Picture, b: &Picture, x: i32, y: i32) -> f64 {
    let around = [(x - 28).max(0), (y - 28).max(0), x + 28, y + 28];
    let grey = |one: &Picture| one.crop(around).grey();
    grey(a).difference(&grey(b)).mean()
}

/// What is to be clicked.
pub struct Aim<'a> {
    /// Only a word for the log.
    pub target: &'a str,
    /// The program whose window has to be in front.
    pub exe: &'a str,
    pub point: (i32, i32),
    pub how: How,
    /// How much may be different around that point.
    pub limit: f64,
    /// Whether what is meant still lies there.
    pub still: &'a dyn Fn(&Window) -> bool,
}

/// So much may be different around a point.
pub const LIMIT: f64 = 30.0;

/// Click a point once, in the window in front.
pub fn click(body: &Body, aim: &Aim) -> Done<Click> {
    let world = &body.world;
    let (x, y) = aim.point;
    if world.shut_out() {
        return Ok(Click::no("secure desktop is showing; stopped"));
    }
    let app = |w: Option<&Window>| w.map_or("nothing".to_owned(), |w| w.app().to_owned());
    let front = world.foreground();
    let Some(win) = front.clone().filter(|w| w.exe == aim.exe) else {
        return Ok(Click::no(format!(
            "expected {} in front, found {}",
            aim.exe.strip_suffix(".exe").unwrap_or(aim.exe),
            app(front.as_ref())
        )));
    };
    if let Some(why) = world.protected(Some(&win)) {
        return Ok(Click::no(why));
    }
    let [l, t, r, b] = world.screen_of(win.hwnd);
    // Only the surroundings are compared: that takes a tenth of the time
    let part = [
        (x - 80).max(l),
        (y - 60).max(t),
        (x + 80).min(r),
        (y + 60).min(b),
    ];
    if part[2] - part[0] < 40 || part[3] - part[1] < 40 {
        return Ok(Click::no("the control is outside the screen"));
    }
    let before = world.shot(part, 0, false)?.picture;
    if !(aim.still)(&win) {
        return Ok(Click::stale("Result changed"));
    }
    if body.line.halted() {
        return Ok(Click::no("stopped"));
    }
    let mine = |w: Option<&Window>| body.own != 0 && w.is_some_and(|w| w.pid == body.own);
    let mut under = world.window_at(x, y);
    if mine(under.as_ref()) {
        // The own bar lies over this place, such as a tab of the browser: it steps aside
        body.emit("aside", []);
        let end = body.now() + 0.8;
        while mine(under.as_ref()) && body.now() < end {
            body.sleep(0.02);
            under = world.window_at(x, y);
        }
    }
    if !world.part_of(under.as_ref(), &win) || mine(under.as_ref()) {
        return Ok(Click {
            over: under.as_ref().map_or(String::new(), |w| w.app().to_owned()),
            ..Click::no(format!(
                "the point ({x}, {y}) is not inside the {} window",
                win.app()
            ))
        });
    }
    let now = world.shot(part, 0, false)?.picture;
    let gap = apart(&before, &now, x - part[0], y - part[1]);
    if gap > aim.limit {
        return Ok(Click::stale(format!(
            "stale: the screen under ({x}, {y}) changed (diff {gap:.0}); not clicked"
        )));
    }
    if world.foreground().is_none_or(|w| w.hwnd != win.hwnd) {
        return Ok(Click::no("the window in front changed; not clicked"));
    }
    if !body.line.flight(x, y, "click") {
        return Ok(Click::no("Preview interrupted"));
    }
    if !body.go((x, y), Pace::QUICK)? {
        return Ok(Click::no("stopped"));
    }
    if !(aim.still)(&win) {
        return Ok(Click::stale("Result changed during flight"));
    }
    let last = world.shot(part, body.own, false)?;
    let under = world.window_at(x, y);
    if body.line.halted()
        || !world.part_of(under.as_ref(), &win)
        || world.protected(under.as_ref()).is_some()
        || under.as_ref().is_some_and(|w| asks_to_sign_in(&w.title))
        || !last.safe(x, y)
        || world.front() != win.hwnd
        || world.shut_out()
        || apart(&before, &last.picture, x - part[0], y - part[1]) > aim.limit
    {
        return Ok(Click::stale("Target changed before click"));
    }
    body.tap(aim.how)?;
    let line = format!("{} {} at {x} {y}", aim.how.name(), aim.target);
    body.step(&line);
    Ok(Click {
        ok: true,
        ..Click::default()
    })
}
