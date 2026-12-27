//! What the user reads out: a password, a code, letters and digits. It goes from the ear into the field, and nowhere else.

use super::{Page, What, blocked, names, or_else, place::BROWSERS, place::warning};
use crate::{
    Done, Halt, Outcome,
    input::{CTRL, ENTER},
    steps::Hands,
};
use std::collections::BTreeSet;
use xenode_mind::window::Window;
use xenode_py::{Str, re, text::Kind};
use xenode_screen::{Seen, form::El};

/// Something that was read out.
#[derive(Clone, Copy, Default)]
pub struct Told<'a> {
    /// "password", "pin", "code", "card", "cvv", "expiry", "phone", "user", or "" for letters.
    pub what: &'a str,
    /// How they call the field.
    pub place: &'a str,
    pub text: &'a str,
    /// They have heard what speaks against it, and want it all the same.
    pub sure: bool,
}

impl Told<'_> {
    /// The place for it is a password field, or nearly one.
    fn hides(&self) -> bool {
        ["password", "pin", "cvv"].contains(&self.what)
    }

    /// It is a secret wherever it stands.
    pub fn is_secret(&self) -> bool {
        self.hides() || ["code", "card"].contains(&self.what)
    }
}

fn words(name: &str) -> BTreeSet<String> {
    let name = name.casefold();
    let all = re!(r"[^\W_]+").all(&name);
    all.into_iter().map(ToOwned::to_owned).collect()
}

/// The one with the cursor, else the first that is still empty.
fn best(page: &Page, found: &[El]) -> Seen<Vec<El>> {
    for el in found {
        if page.focused(*el)? {
            return Ok(vec![*el]);
        }
    }
    for el in found {
        if page.value(*el)?.is_empty() {
            return Ok(vec![*el]);
        }
    }
    Ok(found.first().copied().into_iter().collect())
}

/// The fields that these characters are for, and how many boxes take one each. None: that cannot be told.
pub fn spot(page: &Page, told: &Told) -> Seen<(Vec<El>, usize)> {
    let (what, rows) = (told.what, page.fields()?);
    let hidden = page.hidden(&rows)?;
    let mut cursor = vec![];
    for el in &rows {
        if page.focused(*el)? {
            cursor.push(*el);
        }
    }
    let digits =
        || Ok::<_, xenode_screen::Unseen>(cursor.is_empty() || !page.boxes(&rows)?.is_empty());
    if ["code", "pin"].contains(&what) || what.is_empty() && told.text.is_digit() && digits()? {
        let (codes, size) = page.coded()?;
        if !codes.is_empty() {
            return Ok(if size > 0 {
                (codes, size)
            } else {
                (best(page, &codes)?, 0)
            });
        }
        if !what.is_empty() && !hidden.is_empty() {
            return Ok((best(page, &hidden)?, 0));
        }
    }
    if what == "password" && !hidden.is_empty() {
        // A new one has to be written twice
        let new = if hidden.len() > 1 {
            page.wanted(What::New)?
        } else {
            vec![]
        };
        if let [one, two] = new[..]
            && page.value(one)?.is_empty()
            && page.value(two)?.is_empty()
        {
            return Ok((new, 0));
        }
        return Ok((best(page, &hidden)?, 0));
    }
    if let Some(name) = names::of(what) {
        let found = page.those(&rows, |one| name.has(one))?;
        if !found.is_empty() {
            return Ok((best(page, &found)?, 0));
        }
    }
    if what == "user" {
        let found = page.wanted(What::User)?;
        if !found.is_empty() {
            return Ok((best(page, &found)?, 0));
        }
    }
    let label = words(told.place);
    if !label.is_empty() {
        let found = page.those(&rows, |one| label.is_subset(&words(one)))?;
        if !found.is_empty() {
            return Ok((best(page, &found)?, 0));
        }
    }
    if let Some(first) = cursor.first() {
        return Ok((vec![*first], 0));
    }
    let only = if hidden.len() == 1 { hidden } else { rows };
    Ok((if only.len() == 1 { only } else { vec![] }, 0))
}

impl Hands {
    /// The cursor goes into the field, what is in it is marked, and the characters are written as on a keyboard.
    fn into_field(&mut self, page: &Page, el: El, text: &str) -> Done<()> {
        page.form.focus(el)?;
        let end = page.world.now() + 1.0;
        while !page.focused(el)? && page.world.now() < end {
            page.world.sleep(0.03);
        }
        if !page.focused(el)? {
            return Err(Halt::Fault("the field does not take the cursor".into()));
        }
        self.expected = page.win.hwnd;
        self.chord(CTRL, b'A' as u16)?;
        self.write(text, &[ENTER])
    }

    /// Write what was read out into the field that it is for. `same`: the window is still in front. `seal` is called before the first
    /// character goes out, when that is a secret.
    fn say_in(
        &mut self,
        win: &Window,
        told: &Told,
        same: &dyn Fn() -> bool,
        seal: &dyn Fn(),
    ) -> Done<Outcome> {
        let world = self.body.world.clone();
        let page = Page::open(&*world, win)?;
        let (fields, boxes) = spot(&page, told)?;
        let Some(first) = fields.first().copied() else {
            return Ok(blocked("I see no field for that here.").with("seen", "none"));
        };
        let sealed = !page.hidden(&fields)?.is_empty();
        if page.browser && !told.sure && (sealed || told.is_secret()) {
            let why = page.place()?.err().unwrap_or_default();
            let against = warning(&why);
            if !against.is_empty() {
                return Ok(blocked(against).with("seen", "careful"));
            }
        }
        let many = told.text.size();
        if boxes > 0 && many != boxes {
            let out = blocked(format!(
                "There are {boxes} boxes, and that were {many} characters."
            ));
            let seen = if many < boxes { "more" } else { "many" };
            return Ok(out
                .with("seen", seen)
                .with("want", boxes)
                .with("have", many));
        }
        let name = page.name(first)?.head(60).to_owned();
        if sealed || told.is_secret() {
            seal();
        }
        for by_hand in [false, true] {
            match self.write_in(&page, &fields, boxes, told.text, by_hand, same) {
                Ok(Tried::Moved) => {
                    return Ok(blocked("The page changed, so I stopped.").with("seen", "moved"));
                }
                Ok(Tried::There) => {
                    let seen = if sealed { "sealed" } else { "field" };
                    return Ok(Outcome::done("Filled in.")
                        .with("seen", seen)
                        .with("size", many)
                        .with("name", name)
                        .with("boxes", boxes));
                }
                Ok(Tried::Lost) | Err(Halt::Fault(_)) => {}
                Err(halt) => return Err(halt),
            }
        }
        Ok(Outcome::failed("The field did not take it.").with("seen", "length"))
    }

    fn write_in(
        &mut self,
        page: &Page,
        fields: &[El],
        boxes: usize,
        text: &str,
        by_hand: bool,
        same: &dyn Fn() -> bool,
    ) -> Done<Tried> {
        let mut letters = text.chars();
        for el in fields {
            if !same() || !page.usable(*el)? {
                return Ok(Tried::Moved);
            }
            let one: String = letters.next().into_iter().collect();
            let part = if boxes > 0 { &one } else { text };
            if by_hand {
                self.into_field(page, *el, part)?;
            } else {
                page.form.put(*el, part)?;
            }
        }
        if boxes > 0 && page.wanted(What::Code)?.is_empty() {
            return Ok(Tried::There); // the page has taken the code, and went on by itself
        }
        let size = if boxes > 0 { 1 } else { text.size() };
        let good = page.check(fields, size)?.is("done");
        Ok(if good { Tried::There } else { Tried::Lost })
    }

    /// The same. When it finds no field: a page that is just building itself anew may not hand out its fields for a moment, and the cursor may
    /// stand in the right one all the same.
    pub fn say_it(
        &mut self,
        win: &Window,
        told: &Told,
        same: &dyn Fn() -> bool,
        seal: &dyn Fn(),
    ) -> Done<Outcome> {
        let world = self.body.world.clone();
        let mut turn = 0;
        loop {
            let came = self.say_in(win, told, same, seal)?;
            if came.more.get("seen").is_none_or(|seen| seen != "none") || !same() {
                return Ok(came);
            }
            let kind = (|| {
                let kind = world.focus_name(win)?.0;
                if told.hides() && kind != "secret" && turn > 0 && world.into_sealed(win)? {
                    world.sleep(0.12);
                    return Ok(world.focus_name(win)?.0);
                }
                Ok::<_, xenode_screen::Unseen>(kind)
            })()
            .unwrap_or("");
            if kind == "secret" || kind == "field" && !told.hides() && !told.what.is_empty() {
                if BROWSERS.contains(&&*win.exe) && !told.sure {
                    let why = Page::open(&*world, win)?.place()?.err().unwrap_or_default();
                    let against = warning(&why);
                    if !against.is_empty() {
                        return Ok(blocked(against).with("seen", "careful"));
                    }
                }
                if !same() {
                    return Ok(blocked("The page changed, so I stopped.").with("seen", "moved"));
                }
                if kind == "secret" || told.is_secret() {
                    seal();
                }
                self.write(told.text, &[ENTER])?;
                let seen = if kind == "secret" { "sealed" } else { "field" };
                return Ok(Outcome::done("Filled in.")
                    .with("seen", seen)
                    .with("size", told.text.size())
                    .with("name", "")
                    .with("boxes", 0));
            }
            world.sleep(0.3);
            turn += 1;
            if turn == 3 {
                return Ok(came);
            }
        }
    }

    /// Something that the user has read out. `blind`: write it where the cursor is, whatever that place is.
    pub fn secret(&mut self, told: &Told, blind: bool, seal: &dyn Fn()) -> Done<Outcome> {
        let Some(win) = self.seen_window()?.filter(|win| self.still(win)) else {
            self.body.check()?;
            return Ok(blocked("I can't write in this window.").with("seen", "closed"));
        };
        self.expected = win.hwnd;
        self.keys = true; // the field may be one that Windows does not know, and then only the keyboard gets through
        if blind {
            if told.is_secret() {
                seal();
            }
            self.write(told.text, &[ENTER])?;
            return Ok(Outcome::done("Written.")
                .with("seen", "blind")
                .with("size", told.text.size())
                .with("name", "")
                .with("boxes", 0));
        }
        let eyes = self.clone();
        let same = || eyes.still(&win);
        or_else(self.say_it(&win, told, &same, seal), || {
            blocked("I could not read this window.").with("seen", "none")
        })
    }
}

/// How far one way of writing got.
enum Tried {
    There,
    /// The page is another one now.
    Moved,
    /// The field did not take it.
    Lost,
}
