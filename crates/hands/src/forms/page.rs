//! One window as a sign-in sees it: which fields it has, what they are for, and where they belong.

use super::{
    SLOW, TICK, host, names,
    place::{ANYTHING, BROWSERS},
};
use crate::{Outcome, world::World};
use std::collections::BTreeSet;
use xenode_mind::{
    rows::{BUTTON, COMBO, DOC, EDIT, SPIN},
    window::Window,
};
use xenode_py::Str;
use xenode_screen::{
    Seen, Unseen,
    form::{El, Form, Is, Text},
};
use xenode_secrets::origin;

/// A document: its marks, and its address.
pub type Home = (Vec<i32>, String);

/// What a field is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    User,
    Password,
    /// The password before a change.
    Old,
    /// It has to be written twice.
    New,
    Code,
}

impl What {
    pub fn named(name: &str) -> Option<What> {
        Some(match name {
            "user" => What::User,
            "password" => What::Password,
            "old" => What::Old,
            "new" => What::New,
            "code" => What::Code,
            _ => return None,
        })
    }
}

/// A button of the page.
pub struct Button {
    pub name: String,
    pub el: El,
    /// It comes after the field.
    pub after: bool,
}

/// How far above a control its page may be.
const DEEP: usize = 300;

pub struct Page<'a> {
    pub form: Box<dyn Form + 'a>,
    pub world: &'a dyn World,
    pub win: Window,
    pub browser: bool,
}

impl<'a> Page<'a> {
    pub fn open(world: &'a dyn World, win: &Window) -> Seen<Page<'a>> {
        Ok(Page {
            form: world.form(win)?,
            world,
            win: win.clone(),
            browser: BROWSERS.contains(&&*win.exe),
        })
    }

    // ---- what is there

    pub(super) fn usable(&self, el: El) -> Seen<bool> {
        let rect = self.form.place(el)?;
        Ok(self.form.is(el, Is::Enabled)? == Some(true)
            && self.form.is(el, Is::Hidden)? == Some(false)
            && rect.is_some_and(|r| r[2].min(r[3]) > 0))
    }

    pub(super) fn name(&self, el: El) -> Seen<String> {
        Ok(self.form.text(el, Text::Name)?.unwrap_or_default().squash())
    }

    pub(super) fn value(&self, el: El) -> Seen<String> {
        Ok(self.form.text(el, Text::Value)?.unwrap_or_default())
    }

    /// Whoever does not say plainly that it is none is one.
    pub(super) fn secret(&self, el: El) -> Seen<bool> {
        Ok(self.form.is(el, Is::Secret)? != Some(false))
    }

    pub(super) fn focused(&self, el: El) -> Seen<bool> {
        Ok(self.form.is(el, Is::Focused)? == Some(true))
    }

    /// Every document that this lies in, the innermost first. One of a frame counts like that of the page. `most`: so many are enough.
    fn chain(&self, el: El, most: usize) -> Seen<Vec<Home>> {
        let (mut all, mut now) = (vec![], Some(el));
        for _ in 0..DEEP {
            let Some(el) = now.filter(|_| all.len() < most) else {
                return Ok(all);
            };
            if self.form.kind(el)? == DOC {
                all.push((self.form.id(el)?, self.value(el)?));
            }
            now = self.form.above(el)?;
        }
        Err(Unseen::new("too deep"))
    }

    pub(super) fn documents(&self, el: El) -> Seen<Vec<Home>> {
        self.chain(el, usize::MAX)
    }

    /// The document that this stands in itself.
    fn home(&self, el: El) -> Seen<Option<Home>> {
        Ok(self.chain(el, 1)?.pop())
    }

    /// Every place that this lies in. "" stands for one where no secret may go.
    pub(super) fn places(&self, el: El) -> Seen<BTreeSet<String>> {
        let around = self.documents(el)?;
        Ok(if self.browser {
            around.iter().map(|one| origin(&one.1)).collect()
        } else if !around.is_empty() || self.form.process(el)? != self.win.pid {
            BTreeSet::from([String::new()])
        } else {
            BTreeSet::from([self.world.program(self.win.pid)])
        })
    }

    pub(super) fn fields(&self) -> Seen<Vec<El>> {
        let mut out = vec![];
        // SPIN: a field that takes only numbers, as many pages have for a code
        for el in self.form.search(&[EDIT, COMBO, SPIN])? {
            if self.usable(el)?
                && self.form.is(el, Is::Readonly)? != Some(true)
                && (!self.browser || self.home(el)?.is_some())
            {
                out.push(el);
            }
        }
        Ok(out)
    }

    /// A row of small fields of one size, side by side: a box for each digit of a code. From four to eight, for a date has three.
    pub(super) fn boxes(&self, rows: &[El]) -> Seen<Vec<El>> {
        let place = |el: El| Ok::<_, Unseen>(self.form.place(el)?.unwrap_or_default());
        let right = |line: &[El]| (4..=8).contains(&line.len());
        let mut line: Vec<El> = vec![];
        for el in rows.iter().map(|el| Some(*el)).chain([None]) {
            let [x, y, w, h] = match el {
                Some(el) => place(el)?,
                None => [0; 4],
            };
            if let Some(last) = line.last().copied() {
                let [a, b, wide, high] = place(last)?;
                let apart = (y - b).abs().max((w - wide).abs()).max((h - high).abs()) > 2
                    || !(0..=3 * w).contains(&(x - a - wide));
                let ends = match el {
                    None => true,
                    Some(el) => apart || self.home(el)? != self.home(last)?,
                };
                if ends {
                    if right(&line) {
                        break;
                    }
                    line.clear();
                }
            }
            if let Some(el) = el
                && f64::from(w) <= 1.6 * f64::from(h)
                && !names::OTHER.has(&self.name(el)?)
            {
                line.push(el);
            }
        }
        if !right(&line) {
            line.clear();
        }
        Ok(line)
    }

    /// The fields for a code, and how many digits they take. 0: one field, and nothing tells how many.
    pub(super) fn coded(&self) -> Seen<(Vec<El>, usize)> {
        let rows = self.fields()?;
        let line = self.boxes(&rows)?;
        if !line.is_empty() {
            let many = line.len();
            return Ok((line, many));
        }
        Ok((
            self.those(&rows, |name| {
                names::CODE.has(name) && !names::OTHER.has(name)
            })?,
            0,
        ))
    }

    pub(super) fn those(&self, rows: &[El], fits: impl Fn(&str) -> bool) -> Seen<Vec<El>> {
        let mut out = vec![];
        for el in rows {
            if fits(&self.name(*el)?) {
                out.push(*el);
            }
        }
        Ok(out)
    }

    pub(super) fn hidden(&self, rows: &[El]) -> Seen<Vec<El>> {
        let mut out = vec![];
        for el in rows {
            if self.secret(*el)? {
                out.push(*el);
            }
        }
        Ok(out)
    }

    /// The fields for it. `fill` wants an exact number of them.
    pub fn wanted(&self, what: What) -> Seen<Vec<El>> {
        if what == What::Code {
            return Ok(self.coded()?.0);
        }
        let mut rows = self.fields()?;
        let line = self.boxes(&rows)?;
        rows.retain(|el| !line.contains(el));
        let hidden = self.hidden(&rows)?;
        if what == What::User {
            let Some(first) = hidden.first() else {
                return self.those(&rows, |name| {
                    names::USER.has(name) && !names::SEARCH.has(name)
                });
            };
            // It goes right before the password
            let home = self.home(*first)?;
            let mut before = None;
            for el in rows.iter().take_while(|el| *el != first) {
                if self.home(*el)? == home && !names::SEARCH.has(&self.name(*el)?) {
                    before = Some(*el);
                }
            }
            return Ok(before.into_iter().collect());
        }
        let mut now = self.those(&hidden, |name| names::OLD.has(name))?;
        if now.is_empty() && hidden.len() == 3 {
            now = vec![hidden[0]];
        }
        Ok(match what {
            What::Old if now.is_empty() => hidden,
            What::Old => now,
            What::New => hidden.into_iter().filter(|el| !now.contains(el)).collect(),
            _ => hidden,
        })
    }

    /// The biggest document that can be seen.
    pub(super) fn page(&self) -> Seen<Option<El>> {
        let mut best: Option<(i64, El)> = None;
        for el in self.form.search(&[DOC])? {
            if !self.usable(el)? || self.value(el)?.is_empty() {
                continue;
            }
            let [_, _, w, h] = self.form.place(el)?.unwrap_or_default();
            let size = i64::from(w) * i64::from(h);
            if best.is_none_or(|one| size > one.0) {
                best = Some((size, el));
            }
        }
        Ok(best.map(|one| one.1))
    }

    /// Fields of the browser itself. The address bar is one of them.
    pub(super) fn bars(&self) -> Seen<Vec<El>> {
        let mut out = vec![];
        if self.browser {
            for el in self.form.search(&[EDIT])? {
                if self.form.is(el, Is::Hidden)? == Some(false) && self.home(el)?.is_none() {
                    out.push(el);
                }
            }
        }
        Ok(out)
    }

    /// The cursor is in a field of the browser itself.
    pub(super) fn bar_has_cursor(&self) -> Seen<bool> {
        for el in self.bars()? {
            if self.focused(el)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Where this window belongs, or what to tell the person.
    pub fn place(&self) -> Seen<Result<String, String>> {
        let no = |why: &str| Ok(Err(why.to_owned()));
        let path = self.world.program(self.win.pid);
        if path.is_empty() || ANYTHING.contains(&&*self.win.exe) {
            return no("I can't tell which app this is, so I don't give it passwords.");
        }
        if self.world.replaceable(&path) {
            let more = if self.browser {
                "Try it in Edge."
            } else {
                "Try its website."
            };
            return no(&format!(
                "Other programs could change this app, so I don't give it passwords. {more}"
            ));
        }
        if !self.browser {
            return Ok(Ok(path));
        }
        let mut el = None;
        for one in self.fields()? {
            if self.secret(one)? {
                el = Some(one);
                break;
            }
        }
        let el = match el {
            Some(el) => Some(el),
            None => self.page()?,
        };
        let around = match el {
            Some(el) => self.documents(el)?,
            None => vec![],
        };
        let Some((_, last)) = around.last() else {
            return no("I can't see a website here. Open the sign-in page first.");
        };
        let top = origin(last);
        if top.is_empty() {
            return no(if last.low().starts_with("http:") {
                "This page isn't encrypted. I won't fill in a password here."
            } else {
                "I can't tell which website this is. I won't fill in a password here."
            });
        }
        if around.iter().any(|one| origin(&one.1) != top) {
            return no("The sign-in box comes from another website. I won't fill it in.");
        }
        let mut bars = vec![];
        for el in self.bars()? {
            bars.push(host(&self.value(el)?));
        }
        if !bars.is_empty() && !bars.contains(&host(&top)) {
            return no(
                "The address at the top is not the one of this page. I won't fill in anything here.",
            );
        }
        Ok(Ok(top))
    }

    // ---- what is done

    /// How much the fields hold now. A browser shows a password as one dot for each character, other fields show nothing.
    pub(super) fn check(&self, targets: &[El], size: usize) -> Seen<Outcome> {
        let end = self.world.now() + SLOW;
        let held = loop {
            let mut held = vec![];
            for el in targets {
                held.push(self.value(*el)?.size());
            }
            if held.iter().all(|n| *n >= size) || self.world.now() > end {
                break held;
            }
            self.world.sleep(TICK.min(0.05));
        };
        Ok(if held.iter().any(|n| (1..size).contains(n)) {
            Outcome::failed("The page did not take all of it.").with("seen", "length")
        } else {
            Outcome::done("Filled in.")
        })
    }

    /// The field that shows which form is meant.
    pub(super) fn anchor(&self) -> Seen<Option<El>> {
        let rows = self.fields()?;
        let found = [
            self.wanted(What::Password)?,
            self.wanted(What::Code)?,
            self.wanted(What::User)?,
        ];
        let best = found.iter().find_map(|all| all.last().copied());
        Ok(best.or(if let [one] = rows[..] {
            Some(one)
        } else {
            None
        }))
    }

    /// The buttons in the same document.
    pub(super) fn buttons(&self, field: El, fits: impl Fn(&str) -> bool) -> Seen<Vec<Button>> {
        let (home, mine) = (self.home(field)?, self.form.id(field)?);
        let (mut after, mut found) = (false, vec![]);
        for el in self.form.search(&[EDIT, COMBO, BUTTON])? {
            if self.form.kind(el)? != BUTTON {
                after = after || self.form.id(el)? == mine;
                continue;
            }
            let name = self.name(el)?;
            if !name.is_empty() && fits(&name) && self.usable(el)? && self.home(el)? == home {
                found.push(Button { name, el, after });
                if found.len() > 20 {
                    break;
                }
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::real::Real;
    use std::sync::mpsc::channel;
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, WPARAM},
            System::Threading::GetCurrentThreadId,
            UI::WindowsAndMessaging::*,
        },
        core::w,
    };

    /// Two real fields of this test. They hang on a window that is never on the desktop.
    fn fields(tell: &std::sync::mpsc::Sender<(u32, [isize; 2])>) {
        // SAFETY: own windows, made, used and ended in this thread.
        unsafe {
            let make = |class, style, parent| {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    class,
                    w!(""),
                    style,
                    0,
                    0,
                    200,
                    20,
                    Some(parent),
                    None,
                    None,
                    None,
                )
                .expect("a window")
            };
            let top = make(w!("Static"), WINDOW_STYLE(0), HWND_MESSAGE);
            let field = |style: i32| {
                let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style as u32);
                make(w!("Edit"), style, top).0 as isize
            };
            let made = [field(0), field(ES_PASSWORD)];
            tell.send((GetCurrentThreadId(), made))
                .expect("somebody waits");
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
            _ = DestroyWindow(top);
        }
    }

    #[test]
    fn a_password_field_of_windows() {
        let (tell, told) = channel();
        let thread = std::thread::spawn(move || fields(&tell));
        let (id, made) = told.recv().expect("two fields");
        let (text, world) = ("kT7#pängström€4", Real::new());
        for (hwnd, secret) in made.into_iter().zip([false, true]) {
            let win = Window {
                hwnd,
                pid: std::process::id(),
                exe: "app.exe".into(),
                ..Window::default()
            };
            let page = Page::open(&world, &win).expect("a page");
            let found = page.form.search(&[BUTTON, EDIT]).expect("controls");
            assert_eq!(found.len(), 1);
            assert_eq!(page.secret(found[0]).expect("an answer"), secret);
            page.form.put(found[0], text).expect("it takes the text");
            let out = page.check(&found, text.chars().count()).expect("a look");
            assert!(out.is("done"), "{out:?}");
            let mut there = [0u16; 99];
            let (room, to) = (WPARAM(there.len()), LPARAM(there.as_mut_ptr() as isize));
            // SAFETY: the field writes at most as much as there is room for.
            let size =
                unsafe { SendMessageW(HWND(hwnd as *mut _), WM_GETTEXT, Some(room), Some(to)) };
            assert_eq!(String::from_utf16_lossy(&there[..size.0 as usize]), text);
        }
        // SAFETY: a message to the thread above.
        unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) }.expect("it hears that");
        thread.join().expect("it has ended");
    }
}
