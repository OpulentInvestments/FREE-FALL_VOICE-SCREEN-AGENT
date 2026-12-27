//! Filling in, sending, and what came of it.

use super::{PATIENCE, Page, SLOW, TICK, What, blocked, called, names, or_else, page::Button};
use crate::{Done, Halt, Outcome, steps::Hands, world::World};
use serde::Deserialize;
use std::collections::BTreeSet;
use xenode_mind::window::Window;
use xenode_py::{Str, unique};
use xenode_screen::{Seen, form::El};
use xenode_secrets::{Login, Look, domain, origin};

/// One order of the desk for signing in.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Sign {
    /// The number of the login. "": nothing is saved for this place, and only a code or a button is wanted.
    pub id: String,
    /// "user", "password", "old", "new", "code" or "submit"
    pub what: String,
    /// What comes of the passphrase, in hexadecimal. "": there is none.
    pub key: String,
    /// A code that was read out, or the name of a button.
    pub text: String,
    /// Without a login: the place that the user has seen.
    pub place: String,
    /// "code" when that was filled in before.
    pub had: String,
}

/// Whoever goes along when something is filled in.
pub struct Care<'a> {
    /// The window is still in front, and may be worked in.
    pub same: &'a dyn Fn() -> bool,
    pub stopped: &'a dyn Fn() -> bool,
    /// Gets to know every secret right before it is written, so that it is told nowhere afterwards.
    pub seal: &'a dyn Fn(&str),
}

/// For the conversation: where the window in front belongs, what it asks for, how its buttons are called. No value is told.
pub fn look(world: &dyn World, win: &Window) -> Seen<Look> {
    let page = Page::open(world, win)?;
    let end = world.now() + SLOW;
    let (mut before, mut since) = (None, 0.0);
    let (hidden, user, (codes, digits)) = loop {
        let seen = (
            page.wanted(What::Password)?,
            page.wanted(What::User)?,
            page.coded()?,
        );
        let now = (seen.0.len(), seen.1.len(), seen.2.0.len());
        let when = world.now();
        if before != Some(now) {
            (before, since) = (Some(now), when);
        } else if now != (0, 0, 0) && when - since >= if now.0 > 0 { 0.0 } else { 2.0 * TICK } {
            // A browser lists its controls only after it was asked once, and the password may come after the user name
            break seen;
        }
        if when > end || !page.browser {
            break seen;
        }
        world.sleep(TICK.min(0.15));
    };
    let (place, why) = match page.place()? {
        Ok(place) => (place, String::new()),
        Err(why) => (String::new(), why),
    };
    let field = if place.is_empty() {
        None
    } else {
        page.anchor()?
    };
    let buttons = match field {
        Some(field) => page.buttons(field, |name| called(name, &names::CREATE))?,
        None => vec![],
    };
    let filled = match hidden[..] {
        [one] => !page.value(one)?.is_empty(),
        _ => false,
    };
    Ok(Look {
        place,
        why,
        passwords: hidden.len(),
        user: user.len() == 1,
        code: codes.len() == digits.max(1),
        digits,
        filled,
        buttons: buttons
            .into_iter()
            .filter(|one| one.after)
            .map(|one| one.name)
            .collect(),
    })
}

/// What the person has already written as the user name of a new account.
pub fn typed(world: &dyn World, win: &Window) -> Seen<String> {
    let page = Page::open(world, win)?;
    Ok(match page.wanted(What::User)?[..] {
        [one] => page.value(one)?.bare().to_owned(),
        _ => String::new(),
    })
}

/// The field lies in the place that the login was saved for, and in no other.
fn right(page: &Page, el: El, login: &Login) -> Seen<bool> {
    if !page.usable(el)? {
        return Ok(false);
    }
    let places = page.places(el)?;
    Ok(!places.is_empty() && places.iter().all(|place| login.is_for(place)))
}

/// Put one value into the right field of the page in front. Anything unclear: nothing happens.
pub fn fill(page: &Page, login: &Login, what: What, text: &str, care: &Care) -> Done<Outcome> {
    let secret: &str = match what {
        What::Code => text,
        What::User => &login.user,
        What::Old => &login.old,
        What::Password | What::New => &login.password,
    };
    if secret.is_empty() {
        return Ok(blocked("There is nothing saved for that."));
    }
    let (targets, digits) = if what == What::Code {
        page.coded()?
    } else {
        (page.wanted(what)?, 0)
    };
    if targets.is_empty() {
        let out = blocked("I don't see the field for it here. I didn't fill in anything.");
        return Ok(out.with("seen", "none"));
    }
    let usual = if what == What::New { 2 } else { 1 };
    if targets.len() != if digits > 0 { digits } else { usual } {
        return Ok(blocked(
            "I can't tell which field is the right one. I didn't fill in anything.",
        ));
    }
    let many = secret.size();
    if digits > 0 && many != digits {
        let out = blocked(format!(
            "There are {digits} boxes for the code, and it has {many} digits. I didn't fill in anything."
        ));
        return Ok(out.with("seen", "size"));
    }
    let mut good = (care.same)();
    for el in &targets {
        good = good && right(page, *el, login)?;
    }
    if !good {
        return Ok(blocked("This is not the page the login was saved for."));
    }
    if what != What::User {
        (care.seal)(secret);
    }
    let mut letters = secret.chars();
    for el in &targets {
        // Once more, right before it counts
        if !(care.same)()
            || !right(page, *el, login)?
            || ![What::User, What::Code].contains(&what) && !page.secret(*el)?
        {
            return Ok(blocked("The page changed, so I stopped."));
        }
        if digits > 0 {
            let one: String = letters.next().into_iter().collect();
            page.form.put(*el, &one)?;
        } else {
            page.form.put(*el, secret)?;
        }
    }
    if what == What::Code {
        // Many pages send a code by themselves as soon as it is complete
        let end = page.world.now() + SLOW.min(1.0);
        while page.world.now() < end {
            if page.wanted(What::Code)?.is_empty() {
                return watch(page, login, "code", care);
            }
            page.world.sleep(TICK.min(0.1));
        }
    }
    Ok(page.check(&targets, if digits > 0 { 1 } else { many })?)
}

/// Press the one button that sends the form, or the one that the person named, and look what comes of it. `had`: what was filled in, if it was
/// a code.
pub fn submit(page: &Page, login: &Login, text: &str, had: &str, care: &Care) -> Done<Outcome> {
    let Some(field) = page.anchor()? else {
        return if had.is_empty() {
            Ok(blocked("I can't tell which button belongs to it."))
        } else {
            watch(page, login, had, care)
        };
    };
    let codes = page.wanted(What::Code)?;
    let mut in_codes = false;
    if page.secret(field)? {
        let mine = page.form.id(field)?;
        for el in &codes {
            in_codes = in_codes || page.form.id(*el)? == mine;
        }
    } else {
        in_codes = true;
    }
    let had = if !in_codes {
        "password"
    } else if codes.is_empty() {
        "user"
    } else {
        "code"
    };
    if had == "password" && page.value(field)?.is_empty() {
        return Ok(blocked(
            "The password field is still empty, so I didn't send it.",
        ));
    }
    let words = if had == "code" {
        &**names::CHECK
    } else {
        names::SEND
    };
    let found = page.buttons(field, |name| {
        if text.is_empty() {
            called(name, words)
        } else {
            name == text
        }
    })?;
    if had == "code" && found.is_empty() && text.is_empty() {
        let out = watch(page, login, had, care)?;
        if out.more["seen"] != "still" {
            return Ok(out); // it was sent without a button
        }
    }
    let after: Vec<&Button> = found.iter().filter(|one| one.after).collect();
    let hits: Vec<&Button> = if !text.is_empty() {
        let first = after.first().copied().or(found.first());
        first.into_iter().collect()
    } else if after.len() == 1 {
        after
    } else {
        found.iter().collect()
    };
    let [button] = hits[..] else {
        let all: Vec<String> = if found.is_empty() {
            let short = page.buttons(field, |name| name.size() <= 40)?;
            let after = short.into_iter().filter(|one| one.after);
            after.map(|one| one.name).collect()
        } else {
            found.into_iter().map(|one| one.name).collect()
        };
        let mut all = unique(all);
        all.truncate(4);
        let out = blocked("I filled it in. Which button should I press?");
        return Ok(out.with("seen", "button").with("names", all));
    };
    if !(care.same)() || !right(page, field, login)? || !page.usable(button.el)? {
        return Ok(blocked("The page changed, so I stopped."));
    }
    page.form.press(button.el)?;
    watch(page, login, had, care)
}

/// What the page shows right now, after something was sent. "" for nothing that says anything. And the place, and the digits of a code.
fn shows(
    page: &Page,
    saved: &[&str],
    owners: &BTreeSet<String>,
    had: &str,
) -> Seen<(&'static str, String, usize)> {
    let now = if page.browser {
        let mut now = String::new();
        if let Some(top) = page.page()?
            && let Some((_, address)) = page.documents(top)?.pop()
        {
            now = origin(&address);
        }
        now
    } else {
        page.world.program(page.win.pid)
    };
    let hidden = !page.wanted(What::Password)?.is_empty();
    let (codes, digits) = page.coded()?;
    let known = saved.contains(&&*now);
    let seen = if now.is_empty() {
        ""
    } else if !known && !owners.contains(&domain(&now)) {
        "elsewhere"
    } else if !codes.is_empty() && !hidden && had != "code" {
        "code"
    } else if hidden && had != "password" {
        if known { "password" } else { "elsewhere" }
    } else if had == "user" || hidden || !codes.is_empty() {
        ""
    } else {
        "in"
    };
    Ok((seen, now, digits))
}

/// What the page shows afterwards. While it loads it shows nothing at all, so one look is never enough.
fn watch(page: &Page, login: &Login, had: &str, care: &Care) -> Done<Outcome> {
    let mut saved = vec![&*login.place];
    saved.extend(login.also.iter().map(|place| &**place));
    let mut owners: BTreeSet<String> = saved.iter().map(|place| domain(place)).collect();
    owners.remove("");
    let sent = |seen: &str| Outcome::done("Sent.").with("seen", seen);
    let end = page.world.now() + PATIENCE;
    let (mut last, mut times) = ("", 0);
    while page.world.now() < end && !(care.stopped)() {
        page.world.sleep(TICK);
        let Ok((seen, now, digits)) = shows(page, &saved, &owners, had) else {
            continue; // it is changing right now
        };
        times = if seen == last { times + 1 } else { 1 };
        last = seen;
        if !seen.is_empty() && times >= 3 {
            return Ok(match seen {
                "elsewhere" => sent(seen).with("at", now),
                "code" => sent(seen).with("digits", digits),
                _ => sent(seen),
            });
        }
    }
    Ok(sent("still"))
}

// ---- the order of the desk

/// A code that is about to end is no use.
const ENDS: f64 = 5.0;

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let plain: String = hex.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if !plain.is_ascii() || plain.len() % 2 == 1 {
        return None;
    }
    let pairs = (0..plain.len()).step_by(2);
    pairs
        .map(|n| u8::from_str_radix(&plain[n..n + 2], 16).ok())
        .collect()
}

/// The login that is meant. An error: the file cannot be opened.
fn saved(order: &Sign) -> Result<Option<Login>, ()> {
    if order.id.is_empty() {
        return Ok(Some(Login::new(&order.place, "", String::new())));
    }
    let key = bytes(&order.key).ok_or(())?;
    let all = xenode_secrets::load(&xenode_secrets::file(), &key).map_err(|_| ())?;
    Ok(all.into_iter().find(|one| one.id == order.id))
}

impl Hands {
    /// The window that the person sees. A sign-in page is what is wanted here, so its title is no reason to refuse.
    pub(super) fn seen_window(&self) -> Done<Option<Window>> {
        let world = &self.body.world;
        let ours = |win: &Option<Window>| win.as_ref().is_none_or(|w| w.pid == self.body.own);
        let mut win = world.foreground();
        if self.focus != 0 && ours(&win) {
            self.body.focus(self.focus, 1.0)?;
            win = world.foreground();
        }
        Ok(win.filter(|w| w.pid != self.body.own))
    }

    /// The same window is still in front, and may be worked in.
    pub(super) fn still(&self, win: &Window) -> bool {
        let world = &self.body.world;
        let now = world.foreground();
        !self.body.line.stopped()
            && !world.shut_out()
            && now.is_some_and(|now| {
                (now.hwnd, now.pid) == (win.hwnd, win.pid) && world.protected(Some(&now)).is_none()
            })
    }

    /// Fill in one thing of a saved login, or send the form.
    pub fn sign(&mut self, order: &Sign, seal: &dyn Fn(&str)) -> Done<Outcome> {
        let what = What::named(&order.what);
        let send = order.what == "submit";
        if what.is_none() && !send || order.id.is_empty() && what != Some(What::Code) && !send {
            return Ok(Outcome::failed("I don't know how to do that."));
        }
        let Ok(login) = saved(order) else {
            return Ok(Outcome::failed("I could not open your logins."));
        };
        let Some(login) = login else {
            return Ok(blocked("There is nothing saved for that."));
        };
        let Some(win) = self.seen_window()?.filter(|win| self.still(win)) else {
            self.body.check()?;
            return Ok(blocked("I must not fill in anything in this window."));
        };
        let this = &*self;
        let care = Care {
            same: &|| this.still(&win),
            stopped: &|| this.body.line.stopped(),
            seal,
        };
        or_else(this.sign_in(&win, order, what, &login, &care), || {
            Outcome::failed("I could not read the page, so I stopped.")
        })
    }

    fn sign_in(
        &self,
        win: &Window,
        order: &Sign,
        what: Option<What>,
        login: &Login,
        care: &Care,
    ) -> Done<Outcome> {
        let world = &*self.body.world;
        let page = Page::open(world, win)?;
        if let Err(why) = page.place()? {
            return Ok(blocked(why));
        }
        if page.bar_has_cursor()? {
            // What is being typed at the top may be another address
            let top = page.page()?;
            page.form
                .focus(top.ok_or_else(|| Halt::Fault("there is no page".into()))?)?;
            world.sleep(0.1);
            if page.bar_has_cursor()? {
                return Ok(blocked(
                    "The cursor is in the address bar. Say “press escape”, then try again.",
                ));
            }
        }
        let Some(what) = what else {
            return submit(&page, login, &order.text, &order.had, care);
        };
        let mut text = order.text.clone();
        if what == What::Code && text.is_empty() && !login.totp.is_empty() {
            while 30.0 - world.date().rem_euclid(30.0) < ENDS {
                self.body.check()?;
                world.sleep(0.1);
            }
            text = xenode_secrets::code(&login.totp, world.date())
                .ok_or_else(|| Halt::Fault("that is no secret of an authenticator".into()))?;
        }
        fill(&page, login, what, &text, care)
    }
}
