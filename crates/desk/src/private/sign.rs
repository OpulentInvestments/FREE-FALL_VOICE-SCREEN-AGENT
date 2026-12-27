//! The page in front, signing in, and codes.

use super::{
    keep::After,
    summary, text,
    words::{alike, code, code_in, count, many, spoken_place},
};
use crate::Desk;
use serde_json::Value;
use xenode_mind::{mind::bare, window::Window};
use xenode_py::{Re, Str, re::escape};
use xenode_secrets::{Login, Look, OPEN, Secret, Zeroizing, domain, file, load, locked, stretch};

/// Without a passphrase a wrong one can be tried so often.
const TRIES: u32 = 3;
/// Letters of a message in which a code is looked for.
const MESSAGE: usize = 60_000;

/// Goes on when something is done.
pub(super) type Then = Box<dyn FnOnce(&mut Desk) + Send>;

/// How the passphrase is meant, whatever the ear has put between its words.
pub(super) fn plain(said: &str) -> Zeroizing<String> {
    let words = Zeroizing::new(said.casefold());
    Zeroizing::new(xenode_py::re!(r"[^\w]+").sub(" ", &words).squash())
}

impl Desk {
    // ---- the file, and the page

    /// Read the logins, after the passphrase if there is one. `afresh`: it has to be said in any case.
    pub(super) fn login_open(&mut self, afresh: bool, then: Then) {
        if afresh {
            self.private.key = Zeroizing::default();
        }
        let key = self.private.key.clone();
        let work = move || {
            let salt = locked(&file()).ok()?;
            let closed = salt.is_some() && key.is_empty();
            let logins = if closed {
                None
            } else {
                Some(load(&file(), &key).ok()?)
            };
            Some((salt, logins))
        };
        self.private_job(Box::new(work), |desk, found| {
            let Some((salt, logins)) = found else {
                return desk
                    .private_over("I can't open the file with your logins. I left it as it is.");
            };
            desk.private.salt = salt.unwrap_or(OPEN);
            let Some(logins) = logins else {
                return desk.private_listen("Say your passphrase.", true, |desk, said| {
                    desk.login_unlock(said, then);
                });
            };
            desk.private.talk.logins = logins;
            then(desk);
        });
    }

    fn login_unlock(&mut self, said: &str, then: Then) {
        let (words, salt) = (plain(said), self.private.salt);
        let work = move || {
            let key = Zeroizing::new(stretch(&words, &salt).to_vec());
            let logins = load(&file(), &key).ok()?;
            Some((key, logins))
        };
        self.private_job(Box::new(work), |desk, found| {
            let talk = &mut desk.private.talk;
            let Some((key, logins)) = found else {
                talk.tries += 1;
                if talk.tries >= TRIES {
                    return desk.private_over(
                        "That wasn't it. I'll stop here. Say “log me in” to try again.",
                    );
                }
                return desk.private_listen(
                    "That wasn't it. Say it again, or say cancel.",
                    true,
                    |desk, said| desk.login_unlock(said, then),
                );
            };
            (talk.logins, talk.on) = (logins, false);
            talk.lead = "Open. ".into();
            desk.private.key = key;
            then(desk);
        });
    }

    /// The window that the user works in, when something may be done there.
    fn login_window(&mut self) -> Option<Window> {
        let win = self.body().front_window();
        let win = win.filter(|win| self.world.screen().protected(Some(win)).is_none());
        if win.is_none() {
            self.private_over("I must not work in this window.");
        }
        win
    }

    /// What the window in front is, and what it wants.
    pub(super) fn login_look(&mut self, then: Then) {
        let Some(win) = self.login_window() else {
            return;
        };
        let work = self.world.sign_in(&win);
        self.private_job(work, move |desk, seen: Option<Look>| {
            let Some(seen) = seen else {
                return desk.private_over("I can't read this page. Please try again.");
            };
            if seen.place.is_empty() {
                return desk.private_over(&seen.why);
            }
            let talk = &mut desk.private.talk;
            talk.win = Some(win);
            talk.place.clone_from(&seen.place);
            talk.seen = seen;
            then(desk);
        });
    }

    /// The places of those that were saved for this page.
    pub(super) fn login_here(&self) -> Vec<usize> {
        let talk = &self.private.talk;
        let all = talk.logins.iter().enumerate();
        all.filter(|one| one.1.is_for(&talk.place))
            .map(|one| one.0)
            .collect()
    }

    /// One of several. They are called what the person called them, never by their user names.
    pub(super) fn login_pick(&mut self, found: Vec<usize>, then: Then) {
        if let [one] = found[..] {
            self.private.talk.login = Some(one);
            return then(self);
        }
        let name = |(n, at): (usize, &usize)| match self.private.talk.logins.get(*at) {
            Some(one) if !one.name.is_empty() => one.name.clone(),
            _ => format!("number {}", count(n + 1)),
        };
        let names: Vec<String> = found.iter().enumerate().map(name).collect();
        let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
        let (last, first) = quoted
            .split_last()
            .map_or(("", &[][..]), |all| (all.0, all.1));
        let question = format!(
            "You have {} logins here: {} and {last}. Which one?",
            count(found.len()),
            first.join(", ")
        );
        self.login_which(found, names, question, then);
    }

    fn login_which(&mut self, found: Vec<usize>, names: Vec<String>, question: String, then: Then) {
        let asks = question.clone();
        self.private_listen(&asks, false, move |desk, said| {
            let key = bare(said);
            let is = |name: &str| Re::of(&format!(r"\b{}\b", escape(name)), "").has(&key);
            let hits: Vec<usize> = found
                .iter()
                .zip(&names)
                .filter(|one| is(one.1))
                .map(|one| *one.0)
                .collect();
            if let [one] = hits[..] {
                (desk.private.talk.login, desk.private.talk.on) = (Some(one), false);
                return then(desk);
            }
            desk.login_which(found, names, question, then);
        });
    }

    /// Nothing is saved for this page. A login for one that looks like it is the moment to warn.
    pub(super) fn login_unknown(&mut self) {
        let talk = &self.private.talk;
        let (here, owner) = (spoken_place(&talk.place), domain(&talk.place));
        let there = |one: &Login| {
            let place = spoken_place(&one.place);
            format!("This page is {here}. Your login is for {place}. ")
        };
        let same = |one: &&Login| !owner.is_empty() && domain(&one.place) == owner;
        let near = |one: &&Login| one.place.contains("://") && alike(&talk.place, &one.place);
        let told = if let Some(one) = talk.logins.iter().find(same) {
            there(one) + "If you're sure it's the same service, say “also use it here”."
        } else if let Some(one) = talk.logins.iter().find(near) {
            there(one) + "I won't fill it in here."
        } else {
            format!("I have no login for {here}. Say “save a login”, or “make a new password”.")
        };
        self.private_over(&told);
    }

    // ---- signing in

    pub(super) fn do_login(&mut self) {
        self.login_open(
            false,
            Box::new(|desk| {
                desk.login_look(Box::new(|desk| {
                    let hits = desk.login_here();
                    if !hits.is_empty() {
                        return desk.login_pick(hits, Box::new(Desk::login_sign));
                    }
                    if desk.private.talk.seen.filled {
                        // The browser knows it
                        desk.login_begins();
                        return desk.login_go(&["submit"]);
                    }
                    desk.login_unknown();
                }));
            }),
        );
    }

    fn login_begins(&mut self) {
        let place = spoken_place(&self.private.talk.place);
        self.private_say(&format!("Signing in to {place}."));
    }

    /// The login that it is about.
    pub(super) fn login_now(&mut self) -> Option<&mut Login> {
        let talk = &mut self.private.talk;
        talk.login.and_then(|at| talk.logins.get_mut(at))
    }

    pub(super) fn login_sign(&mut self) {
        let named = self.login_now().is_some_and(|one| !one.user.is_empty());
        let seen = self.private.talk.seen.clone();
        if seen.passwords == 0 && !seen.code && !seen.user {
            return self
                .private_over("I don't see a sign-in form here. Open the sign-in page first.");
        }
        if seen.code && seen.passwords == 0 {
            return self.login_wants_code();
        }
        if seen.passwords == 0 && !named {
            return self.private_over("This page wants a user name, and I have none for it.");
        }
        self.login_begins();
        let mut steps = vec![];
        if seen.user && named {
            steps.push("user");
        }
        if seen.passwords > 0 {
            steps.push("password");
        }
        steps.push("submit");
        self.login_go(&steps);
    }

    /// One step after the other, as long as they work.
    fn login_go(&mut self, steps: &[&'static str]) {
        self.login_goes(steps, &[]);
    }

    /// `more`: what goes with the first of them.
    pub(super) fn login_goes(&mut self, steps: &[&'static str], more: &[(&str, &str)]) {
        let Some((what, rest)) = steps.split_first() else {
            return;
        };
        let (what, rest) = (*what, rest.to_vec());
        self.private_step(what, more, move |desk, outcome| {
            if text(outcome, "status") != "done" {
                let names = outcome["names"].as_array().into_iter().flatten();
                let names: Vec<String> = names
                    .filter_map(|one| Some(one.as_str()?.to_owned()))
                    .collect();
                if text(outcome, "seen") == "button" && !names.is_empty() {
                    return desk.login_which_button(names);
                }
                return desk.private_over(summary(outcome));
            }
            if what == "submit" {
                return desk.login_came(outcome);
            }
            desk.login_go(&rest);
        });
    }

    /// A form was sent, and this is what the page showed then.
    fn login_came(&mut self, outcome: &Value) {
        if text(outcome, "seen") == "code" {
            self.private.talk.seen.digits = outcome["digits"].as_u64().unwrap_or(0) as usize;
        }
        match self.private.talk.after {
            After::Sent => self.login_sent(outcome),
            After::Created => self.login_created(outcome),
            After::Changed => self.login_changed(outcome),
        }
    }

    fn login_which_button(&mut self, names: Vec<String>) {
        let (last, first) = names
            .split_last()
            .map_or(("", &[][..]), |all| (all.0, all.1));
        let or = if first.is_empty() { "" } else { ", or " };
        let question = format!(
            "I filled it in. Which button should I press? {}{or}{last}.",
            first.join(", ")
        );
        self.private_listen(&question, false, move |desk, said| {
            let key = bare(said);
            let is = |name: &&String| !bare(name).is_empty() && key.contains(&bare(name));
            // The longest one, and of two that are as long the later one
            match names.iter().filter(is).max_by_key(|name| name.size()) {
                Some(name) => desk.login_goes(&["submit"], &[("text", name)]),
                None => desk.login_which_button(names),
            }
        });
    }

    /// What came of it.
    pub(super) fn login_sent(&mut self, outcome: &Value) {
        let (has, old) = self
            .login_now()
            .map_or((false, false), |one| (true, !one.old.is_empty()));
        match text(outcome, "seen") {
            "in" => {
                let more = match &self.pending {
                    Some((_, asked, _)) if !asked.contains("“continue”") => {
                        format!(" And my question from before: {asked}")
                    }
                    None if self.plan.hold.is_empty() => String::new(),
                    _ => " Say “continue” when I should go on.".into(),
                };
                self.private_over(&format!("You're signed in, as far as I can see.{more}"));
            }
            "code" => self.login_wants_code(),
            "password" if has => self.login_go(&["password", "submit"]),
            "elsewhere" => {
                match text(outcome, "at") {
                    "" => {}
                    at => at.clone_into(&mut self.private.talk.place),
                }
                self.login_unknown();
            }
            _ if old => self.private_ask(
                "It may not have accepted it. I still have the password from before, and can try that one. Shall I?",
                "",
                |desk| {
                    // Neither of the two is thrown away here: nobody has said yet which one is right
                    if let Some(one) = desk.login_now() {
                        std::mem::swap(&mut one.password, &mut one.old);
                    }
                    if desk.login_store() {
                        desk.login_look(Box::new(Desk::login_sign));
                    }
                },
            ),
            _ => self.private_over("It may not have accepted it. Please have a look."),
        }
    }

    // ---- codes

    pub(super) fn do_code(&mut self) {
        let key = self.private.key.clone();
        let work = move || load(&file(), &key).ok();
        self.private_job(Box::new(work), |desk, found| {
            desk.private.talk.logins = found.unwrap_or_default(); // without a passphrase the code is simply read out
            desk.login_look(Box::new(|desk| {
                desk.private.talk.login = match desk.login_here()[..] {
                    [one] => Some(one),
                    _ => None,
                };
                if !desk.private.talk.seen.code {
                    return desk.private_over("I don't see a field for a code here. You can click into it and dictate the code.");
                }
                desk.login_wants_code();
            }));
        });
    }

    pub(super) fn login_wants_code(&mut self) {
        let (mail, _) = std::mem::take(&mut self.private.mail);
        let makes = self.login_now().is_some_and(|one| !one.totp.is_empty());
        if !mail.is_empty() || makes {
            return self.login_fill_code(&mail);
        }
        self.private_listen(
            "It wants a code. Read it to me, in pairs.",
            true,
            |desk, said| desk.login_read_code(said, Secret::default()),
        );
    }

    /// Where nothing tells how many digits a code has, six are usual, and the same again counts.
    fn login_read_code(&mut self, said: &str, before: Secret) {
        let (found, known) = (Secret::from(code(said)), self.private.talk.seen.digits);
        let usual = if known > 0 { known } else { 6 };
        if found.size() == usual || !found.is_empty() && found == before && known == 0 {
            return self.login_fill_code(&found);
        }
        let size = count(usual);
        let prompt = if found.is_empty() {
            format!("I didn't get that. Read me the {size} digits, in pairs please.")
        } else {
            let heard = many(found.size(), "digit").low();
            format!("I heard {heard}. It should be {size}. Again, in pairs please.")
        };
        self.private_listen(&prompt, true, |desk, said| {
            desk.login_read_code(said, found);
        });
    }

    fn login_fill_code(&mut self, given: &str) {
        let size = if given.is_empty() { 6 } else { given.size() }; // an authenticator shows six
        let more = [("text", given)];
        let more = if given.is_empty() { &[][..] } else { &more };
        self.private_step("code", more, move |desk, outcome| {
            let seen = text(outcome, "seen");
            if text(outcome, "status") != "done" {
                let more = if seen == "size" {
                    ""
                } else {
                    " You can click into the field and dictate the code."
                };
                return desk.private_over(&format!("{}{more}", summary(outcome)));
            }
            desk.private_say(&format!("{}. Filled in.", many(size, "digit")));
            if !seen.is_empty() {
                return desk.login_came(outcome); // the page has sent it by itself
            }
            desk.login_goes(&["submit"], &[("had", "code")]);
        });
    }

    /// The code out of a message goes to the sign-in page.
    pub(super) fn do_message(&mut self) {
        let Some(win) = self.login_window() else {
            return;
        };
        let screen = self.world.screen();
        let work = move || screen.page_text(&win, MESSAGE).ok();
        self.private_job(Box::new(work), |desk, page: Option<String>| {
            let page = Zeroizing::new(page.unwrap_or_default());
            let Some((code, sender)) = code_in(&page) else {
                return desk
                    .private_over("I see no code here. Open the message with the code first.");
            };
            let sender = if sender.is_empty() {
                "but I can't see who sent it.".to_owned()
            } else {
                format!("from \"{sender}\". Is that who you expect?")
            };
            let code = Secret::from(code);
            desk.private_ask(
                &format!("A six digit code, {sender} I can keep it for the sign-in page. Shall I?"),
                "",
                move |desk| {
                    desk.private.mail = (code, desk.now);
                    desk.private_over("Okay. Go to the sign-in page and say “read in the code”.");
                },
            );
        });
    }
}
