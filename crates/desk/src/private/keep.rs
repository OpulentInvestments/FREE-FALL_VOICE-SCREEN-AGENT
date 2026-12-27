//! Keeping a login, a new password that nobody says, and what else belongs to the care of them.

use super::{
    sign::{Then, plain},
    text,
    words::{
        card, count, group, many, nobody, spoken_character, spoken_place, spoken_user, user_name,
    },
};
use crate::Desk;
use serde_json::Value;
use std::{fs, io::Write, path::Path};
use xenode_mind::{
    mind::{agreed, bare, refused},
    spelling::characters,
};
use xenode_py::{Str, re, text::decimal};
use xenode_secrets::{
    Login, SETS, Secret, Zeroizing, code, domain, export, file, locked, make, save, stretch,
};

const LOST: &str = "Other programs on this PC could read it. It is lost when somebody else resets your Windows password, so make a copy with “export my logins”.";
const SPELL: &str = "Spell it in groups of four, with words like Alpha for A. Say capital for big letters, and done at the end.";
/// So many words a passphrase has at least.
const WORDS: usize = 6;

/// What the spelled characters are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Finish {
    Password,
    /// The key of an authenticator.
    Key,
}

/// What comes after the user name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Named {
    Password,
    Create,
}

/// What a form was sent for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum After {
    Sent,
    Created,
    Changed,
}

impl Desk {
    pub(super) fn login_store(&mut self) -> bool {
        let private = &self.private;
        let kept = save(&file(), &private.talk.logins, &private.key, &private.salt);
        if kept.is_err() {
            self.private_over("I could not save it. Is the disk full?");
        }
        kept.is_ok()
    }

    /// Open the file, look at the page, and go on.
    fn login_with_page(&mut self, then: Then) {
        self.login_open(false, Box::new(|desk| desk.login_look(then)));
    }

    // ---- a login that the person has

    pub(super) fn do_save(&mut self) {
        self.login_with_page(Box::new(|desk| {
            desk.private.talk.named = Named::Password;
            let place = spoken_place(&desk.private.talk.place);
            desk.private_listen(
                &format!("For {place}. Nothing you say now leaves this PC or is shown. What's the user name? You can say it or spell it."),
                true,
                Desk::login_hear_user,
            );
        }));
    }

    fn login_hear_user(&mut self, said: &str) {
        let (key, local) = (Zeroizing::new(bare(said)), self.private.talk.local);
        if re!(r"(?:dont|do not) (?:read|say|repeat)\b").starts(&key) {
            self.private.talk.silent = true;
            return self.private_listen(
                "Okay. What's the user name?",
                local,
                Desk::login_hear_user,
            );
        }
        let user = if nobody(&key) {
            Secret::default()
        } else {
            user_name(said).into()
        };
        let talk = &mut self.private.talk;
        talk.user = user;
        if talk.silent || talk.user.is_empty() {
            return self.login_named();
        }
        let aloud = Zeroizing::new(format!(
            "{}. I'll take it like that. Shall I?",
            spoken_user(&talk.user, talk.letters)
        ));
        const PROMPT: &str = "Is the user name right?";
        self.private_waits_for(PROMPT, local, false, Box::new(Desk::login_check_user));
        self.private_aloud(&aloud, PROMPT);
    }

    fn login_check_user(&mut self, said: &str) {
        let key = Zeroizing::new(bare(said));
        if agreed(&key) {
            return self.login_named();
        }
        self.private.talk.letters = true;
        let rest = Zeroizing::new(re!(r"^\W*(?:no|nope|wrong)\b\W*", "i").sub("", said));
        if refused(&key) && !re!(r"\w@\w").has(&rest) {
            let local = self.private.talk.local;
            return self.private_listen("Say it again, or spell it.", local, Desk::login_hear_user);
        }
        self.login_hear_user(&rest);
    }

    fn login_named(&mut self) {
        match self.private.talk.named {
            Named::Password => {
                self.private.talk.finish = Finish::Password;
                self.login_spells(&format!(
                    "Now the password. {SPELL} People near you can hear it."
                ));
            }
            Named::Create => self.login_create(),
        }
    }

    /// The next phrase is a group of characters.
    fn login_spells(&mut self, prompt: &str) {
        self.private_waits_for(prompt, true, true, Box::new(Desk::login_spell));
        self.private_say(prompt);
    }

    /// A group of characters, a word like “done”, or both in one breath.
    fn login_spell(&mut self, said: &str) {
        let (some, word) = group(said);
        let groups = &mut self.private.talk.groups;
        let mut reply = String::new();
        if !some.bare().is_empty() {
            let (found, unknown) = characters(some);
            if !unknown.is_empty() || found.is_empty() {
                return self
                    .login_spells("I didn't get all of that. Please say the whole group again.");
            }
            reply = format!("{}.", count(found.size()).capitalize());
            groups.push(found.into());
        }
        let word = word.as_str();
        if matches!(word, "start over" | "start again") {
            groups.clear();
            reply = "Okay, from the beginning.".into();
        } else if word.ends_with("last group") {
            groups.pop();
        }
        let size: usize = groups.iter().map(|one| one.size()).sum();
        let so_far = if size > 0 {
            format!("{} so far.", count(size).capitalize())
        } else {
            "Nothing yet. Go on, or say cancel.".into()
        };
        if word.ends_with("last two") && size > 0 {
            return self.private_listen("Is anyone listening in?", true, Desk::login_last_two);
        }
        if word.ends_any(&["last group", "how many", "last two"]) {
            reply = so_far;
        } else if !word.is_empty() && !word.contains("start") {
            if size > 0 {
                let whole = self.login_whole();
                return match self.private.talk.finish {
                    Finish::Password => self.login_keep(whole),
                    Finish::Key => self.login_keep_key(whole),
                };
            }
            reply = so_far;
        } else if groups.len() > 1 {
            reply += " ";
            reply += &so_far;
        }
        self.login_spells(&reply);
    }

    /// All characters so far.
    fn login_whole(&self) -> Secret {
        let mut whole = Secret::default();
        for one in &self.private.talk.groups {
            whole.push(one);
        }
        whole
    }

    fn login_last_two(&mut self, said: &str) {
        let key = bare(said);
        if agreed(&key) {
            return self.login_spells("Then I don't say them. Go on, or say done.");
        }
        if !refused(&key) {
            return self.private_listen("Is anyone listening in?", true, Desk::login_last_two);
        }
        let whole = self.login_whole();
        let last: Vec<String> = whole.tail(-2).chars().map(spoken_character).collect();
        let aloud = Zeroizing::new(format!("{}.", last.join(", ")));
        const PROMPT: &str = "Go on, or say done.";
        self.private_waits_for(PROMPT, true, true, Box::new(Desk::login_spell));
        self.private_aloud(&aloud, PROMPT);
    }

    fn login_keep(&mut self, password: Secret) {
        if card(&password) {
            return self.private_over("That looks like a card number. I don't keep those.");
        }
        self.private.talk.lead = format!("{}. Saved. ", many(password.size(), "character"));
        self.private.talk.on = false;
        let (fresh, now) = (self.login_entry(), self.world.date());
        if let Some(one) = self.login_now() {
            (one.password, one.old, one.changed) = (password, Secret::default(), now);
        }
        if !self.login_store() {
            return;
        }
        if fresh && self.login_here().len() > 1 {
            return self.private_listen(
                "You have more than one login here. What shall I call this one?",
                false,
                Desk::login_name,
            );
        }
        self.login_saved();
    }

    /// The login for this place and user, a new one if need be. Whether it is new.
    fn login_entry(&mut self) -> bool {
        let here = self.login_here();
        let talk = &mut self.private.talk;
        let user = Zeroizing::new(talk.user.casefold());
        let mine = |at: &&usize| talk.logins[**at].user.casefold() == *user;
        talk.login = here.iter().find(mine).copied();
        if talk.login.is_some() {
            return false;
        }
        let id = (0..8).filter_map(|_| char::from_digit(self.world.dice(16) as u32, 16));
        let one = Login::new(&talk.place, &talk.user, id.collect());
        talk.logins.push(one);
        talk.login = Some(talk.logins.len() - 1);
        true
    }

    fn login_name(&mut self, said: &str) {
        let (name, here) = (bare(said), self.login_here());
        let talk = &mut self.private.talk;
        let Some(mine) = talk.login else { return };
        let others: Vec<usize> = here.into_iter().filter(|at| *at != mine).collect();
        let unnamed = |at: &usize| talk.logins[*at].name.is_empty();
        let one = if unnamed(&mine) {
            mine
        } else {
            others.iter().copied().find(unnamed).unwrap_or(mine)
        };
        let taken = others
            .iter()
            .chain([&mine])
            .any(|at| talk.logins[*at].name == name);
        if name.is_empty() || name.words().len() > 3 || taken {
            return self.private_listen(
                "Please say another short name, like home or work.",
                false,
                Desk::login_name,
            );
        }
        talk.logins[one].name = name;
        if !self.login_store() {
            return;
        }
        let logins = &self.private.talk.logins;
        if others.iter().any(|at| logins[*at].name.is_empty()) {
            return self.private_listen(
                "And what shall I call the other one?",
                false,
                Desk::login_name,
            );
        }
        self.login_saved();
    }

    fn login_saved(&mut self) {
        let talk = &self.private.talk;
        let note = if talk.logins.len() == 1 {
            format!("{LOST} ")
        } else {
            String::new()
        };
        if talk.seen.passwords > 0 || talk.seen.user {
            return self.private_ask(
                &format!("{note}I can sign in with it now. Shall I?"),
                "",
                |desk| desk.login_look(Box::new(Desk::login_sign)),
            );
        }
        let told = match note.bare() {
            "" => "Say “log me in” on the sign-in page.",
            note => note,
        };
        self.private_over(told);
    }

    pub(super) fn do_also(&mut self) {
        self.login_with_page(Box::new(|desk| {
            if !desk.login_here().is_empty() {
                return desk.private_over("I already have a login for this page. Say “log me in”.");
            }
            let talk = &mut desk.private.talk;
            let (owner, place) = (domain(&talk.place), talk.place.clone());
            let mut first = None;
            for one in &mut talk.logins {
                if !owner.is_empty() && domain(&one.place) == owner {
                    one.also.push(place.clone());
                    first.get_or_insert_with(|| spoken_place(&one.place));
                }
            }
            let Some(first) = first else {
                return desk.private_over(
                    "This page belongs to somebody else, so I don't use your login here.",
                );
            };
            if desk.login_store() {
                desk.private_over(&format!(
                    "Okay. Your login for {first} is for {} too. Say “log me in”.",
                    spoken_place(&place)
                ));
            }
        }));
    }

    // ---- a new password that nobody says

    /// `size`: how many characters they want, "" when they have not said it.
    pub(super) fn do_make(&mut self, size: &str) {
        if !size.is_empty() {
            let digits: Option<Vec<u32>> = size.chars().map(decimal).collect();
            let size = digits.filter(|all| all.len() < 4).map_or(0, |all| {
                all.iter().fold(0, |sum, one| 10 * sum + *one as usize)
            });
            if !(8..=64).contains(&size) {
                return self.private_over("Please ask for eight to sixty-four characters.");
            }
            (self.private.talk.size, self.private.talk.sets) = (size, 3);
        }
        self.login_with_page(Box::new(|desk| {
            if desk.private.talk.seen.passwords == 0 {
                return desk.private_over("I don't see a field for a password here. Open the page for the new account first.");
            }
            let place = spoken_place(&desk.private.talk.place);
            desk.private_ask(
                &format!("I'll make one for {place}, save it, and fill it in twice. Shall I?"),
                "",
                Desk::login_whose,
            );
        }));
    }

    fn login_whose(&mut self) {
        let Some(win) = self.private.talk.win.clone() else {
            return;
        };
        let work = self.world.written_name(&win);
        self.private_job(work, |desk, user: Option<String>| {
            let talk = &mut desk.private.talk;
            talk.user = user.unwrap_or_default().into();
            if !talk.user.is_empty() {
                return desk.login_create();
            }
            (talk.named, talk.local) = (Named::Create, false);
            desk.private_listen(
                "What's the user name? You can say it or spell it.",
                false,
                Desk::login_hear_user,
            );
        });
    }

    /// On the disk first, then on the page: whatever goes wrong later, the person can still get in.
    fn login_create(&mut self) {
        (self.private.talk.on, self.private.talk.after) = (false, After::Created);
        if !self.login_entry()
            && let Some(one) = self.login_now()
            && one.old.is_empty()
        {
            one.old = one.password.clone();
        }
        self.login_renew();
    }

    fn login_renew(&mut self) {
        let talk = &self.private.talk;
        let (size, sets) = (talk.size, &SETS[..talk.sets]);
        let password = make(size, sets, |below| self.world.dice(below));
        let now = self.world.date();
        if let Some(one) = self.login_now() {
            (one.password, one.changed) = (password.as_str().into(), now);
        }
        if self.login_store() {
            self.private_step("new", &[], Desk::login_filled);
        }
    }

    fn login_filled(&mut self, outcome: &Value) {
        if text(outcome, "status") == "done" {
            return match self.private.talk.after {
                After::Changed => self.private_step("old", &[], Desk::login_ready),
                _ => self.login_ready(outcome),
            };
        }
        if text(outcome, "seen") != "length" {
            let told = format!("I could not fill it in. {}", text(outcome, "summary"));
            return self.login_give_up(&told);
        }
        if self.private.talk.sets < SETS.len() {
            return self.login_give_up("The page doesn't take it. Say “make a password with twelve characters”, or another number.");
        }
        self.private.talk.sets = 3;
        self.private_ask_or(
            "The page doesn't take it. I can try letters and digits only. Shall I?",
            "",
            Desk::login_renew,
            |desk| desk.login_give_up("Okay."),
        );
    }

    /// The old password counts again, and the new one is gone.
    fn login_back(&mut self) {
        if let Some(one) = self.login_now() {
            one.password = std::mem::take(&mut one.old);
        }
    }

    fn login_give_up(&mut self, why: &str) {
        if self.private.talk.after != After::Changed {
            return self.private_over(&format!("The password is saved. {why}"));
        }
        self.login_back();
        if self.login_store() {
            self.private_over(&format!("{why} The old one still counts."));
        }
    }

    fn login_ready(&mut self, outcome: &Value) {
        if text(outcome, "status") != "done" {
            let why = format!(
                "I could not fill in the old one. {}",
                text(outcome, "summary")
            );
            return self.login_give_up(&why);
        }
        let [name] = &self.private.talk.seen.buttons[..] else {
            return self.login_by_hand("Saved and filled in.");
        };
        let name = name.clone();
        self.private_ask_or(
            &format!("Saved and filled in. I can press “{name}” now. Shall I?"),
            "",
            move |desk| desk.login_goes(&["submit"], &[("text", &name)]),
            |desk| desk.login_by_hand("Okay."),
        );
    }

    fn login_by_hand(&mut self, said: &str) {
        let told = format!("{said} Please press the button of the page yourself.");
        if self.private.talk.after == After::Changed {
            return self.private_listen(
                &format!("{told} Then tell me: did the page accept it?"),
                false,
                Desk::login_accepted,
            );
        }
        self.private_over(&told);
    }

    pub(super) fn login_created(&mut self, outcome: &Value) {
        match text(outcome, "seen") {
            "code" => {
                self.private.talk.after = After::Sent;
                self.login_wants_code();
            }
            "still" => self.private_over(
                "The page still shows the form. Please have a look. The password is saved.",
            ),
            _ => self.private_over("Done, as far as I can see. The password is saved."),
        }
    }

    pub(super) fn do_change(&mut self) {
        self.login_with_page(Box::new(|desk| {
            let hits = desk.login_here();
            if hits.is_empty() {
                return desk.login_unknown();
            }
            if desk.private.talk.seen.passwords == 0 {
                return desk.private_over("I don't see a field for a password here. Open the page where you change it first.");
            }
            desk.login_pick(
                hits,
                Box::new(|desk| {
                    desk.private_ask(
                        "I'll fill in the old one and a new one. I keep the old one until you tell me that the new one works. Shall I?",
                        "",
                        |desk| {
                            desk.private.talk.after = After::Changed;
                            if let Some(one) = desk.login_now() {
                                one.old = one.password.clone();
                            }
                            desk.login_renew();
                        },
                    );
                }),
            );
        }));
    }

    pub(super) fn login_changed(&mut self, outcome: &Value) {
        if text(outcome, "seen") == "code" {
            return self.login_wants_code();
        }
        self.private_listen("Did the page accept it?", false, Desk::login_accepted);
    }

    fn login_accepted(&mut self, said: &str) {
        let key = bare(said);
        if agreed(&key) {
            if let Some(one) = self.login_now() {
                one.old = Secret::default();
            }
            if self.login_store() {
                self.private_over("Good. The old one is deleted.");
            }
        } else if refused(&key) {
            self.login_back();
            if self.login_store() {
                self.private_over("Okay. The old one counts again.");
            }
        } else {
            self.private_listen(
                "Did the page accept it? Or say cancel, and I keep both.",
                false,
                Desk::login_accepted,
            );
        }
    }

    // ---- care

    /// `name`: for which place, "" for the page in front.
    pub(super) fn do_delete(&mut self, name: String) {
        self.login_open(
            true,
            Box::new(move |desk| {
                if name.is_empty() {
                    return desk.login_look(Box::new(|desk| {
                        let found = desk.login_here();
                        desk.login_delete(found, "");
                    }));
                }
                let is = |one: &Login| {
                    let host = if one.place.contains("://") {
                        one.place.rpartition("//").2.to_owned()
                    } else {
                        spoken_place(&one.place).low()
                    };
                    let owner = domain(&one.place);
                    host == name
                        || host.ends_with(&format!(".{name}"))
                        || name == one.name
                        || name == owner.split('.').next().unwrap_or("")
                };
                let all = desk.private.talk.logins.iter().enumerate();
                let found = all.filter(|one| is(one.1)).map(|one| one.0).collect();
                desk.login_delete(found, &name);
            }),
        );
    }

    fn login_delete(&mut self, found: Vec<usize>, name: &str) {
        if found.is_empty() {
            let place = if name.is_empty() {
                spoken_place(&self.private.talk.place)
            } else {
                name.replace('.', " dot ").replace('-', " dash ")
            };
            return self.private_over(&format!("I have no login for {place}."));
        }
        self.login_pick(
            found,
            Box::new(|desk| {
                let place = desk.login_now().map(|one| spoken_place(&one.place));
                desk.private_ask(
                    &format!("This deletes the saved login for {}. It can't be undone. Say “delete it”. Shall I?", place.unwrap_or_default()),
                    "delete",
                    |desk| {
                        let talk = &mut desk.private.talk;
                        if let Some(at) = talk.login.take() {
                            talk.logins.remove(at);
                        }
                        if desk.login_store() {
                            desk.private_over("Deleted.");
                        }
                    },
                );
            }),
        );
    }

    pub(super) fn do_export(&mut self) {
        self.login_open(
            true,
            Box::new(|desk| {
                let size = desk.private.talk.logins.len();
                if size == 0 {
                    return desk.private_over("You have no saved logins.");
                }
                let folder = desk.world.documents();
                let away = folder
                    .iter()
                    .any(|part| part.to_string_lossy().low().starts_with("onedrive"));
                let cloud = if away {
                    " This folder is copied to OneDrive, too."
                } else {
                    ""
                };
                let what = if size == 1 {
                    "your saved password".to_owned()
                } else {
                    format!("all {} passwords", count(size))
                };
                desk.private_ask(
                    &format!("This writes {what} into a file that anyone on this PC can read.{cloud} Say “export them”. Shall I?"),
                    "export",
                    move |desk| desk.login_export(&folder),
                );
            }),
        );
    }

    fn login_export(&mut self, folder: &Path) {
        let logins = &self.private.talk.logins;
        let (all, keys) = (
            export(logins),
            logins.iter().any(|one| !one.totp.is_empty()),
        );
        for n in 1..100 {
            let name = if n > 1 {
                format!("logins {n}")
            } else {
                "logins".to_owned()
            };
            let path = folder.join(format!("{name}.csv"));
            // Never over a file of the person
            let file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path);
            let mut file = match file {
                Ok(file) => file,
                Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => break,
            };
            if file.write_all(all.as_bytes()).is_err() {
                drop(file);
                _ = fs::remove_file(&path); // half of the passwords help nobody
                break;
            }
            self.private.exported = Some(path);
            let keys = if keys {
                " The keys of authenticators are not in it."
            } else {
                ""
            };
            return self.private_over(&format!("The file is in Documents, called {name}.{keys} Import it, then say “delete the export”."));
        }
        self.private_over("I could not write the file.");
    }

    pub(super) fn do_unexport(&mut self) {
        let there = self.private.exported.clone().filter(|path| path.exists());
        let Some(path) = there else {
            return self.private_over(
                "I don't know of an export. Look in Documents for a file called logins.",
            );
        };
        if fs::remove_file(path).is_err() {
            return self.private_over("I could not delete it. Is the file still open somewhere?");
        }
        self.private.exported = None;
        self.private_over("The export is deleted.");
    }

    pub(super) fn do_lock(&mut self) {
        self.private.key = Zeroizing::default();
        match locked(&file()) {
            Ok(Some(_)) => self.private_over("Locked."),
            Ok(None) => self.private_over(
                "Your logins have no passphrase yet. Say “set a passphrase” to add one.",
            ),
            Err(_) => self.private_failed(),
        }
    }

    pub(super) fn do_passphrase(&mut self) {
        self.login_open(
            false,
            Box::new(|desk| {
                desk.private_listen(
                    "Say at least six words that nobody would guess. People near you can hear them.",
                    true,
                    Desk::login_first_time,
                );
            }),
        );
    }

    fn login_first_time(&mut self, said: &str) {
        let first = plain(said);
        let few = first.words().len() < WORDS;
        self.private.talk.first = first.as_str().into();
        if few {
            return self.private_listen(
                "Please take at least six words.",
                true,
                Desk::login_first_time,
            );
        }
        self.private_listen("Say it once more.", true, Desk::login_second_time);
    }

    fn login_second_time(&mut self, said: &str) {
        let first = std::mem::take(&mut self.private.talk.first);
        if *plain(said) != *first {
            return self.private_listen(
                "That was not the same. Say the whole passphrase again, from the beginning.",
                true,
                Desk::login_first_time,
            );
        }
        let salt: [u8; 16] = std::array::from_fn(|_| self.world.dice(256) as u8);
        let work = move || Some(Zeroizing::new(stretch(&first, &salt).to_vec()));
        self.private_job(Box::new(work), move |desk, key| {
            let private = &mut desk.private;
            let there = key.is_some();
            let before = (
                std::mem::replace(&mut private.key, key.unwrap_or_default()),
                std::mem::replace(&mut private.salt, salt),
            );
            if !there || !desk.login_store() {
                (desk.private.key, desk.private.salt) = before;
                return desk.private_over("I could not save it. Nothing has changed.");
            }
            desk.private_over("Saved. I ask for it after a start, after the lock screen, and when you say “lock my logins”. Without it nobody can open your logins, and I can't either.");
        });
    }

    pub(super) fn do_totp(&mut self) {
        self.login_with_page(Box::new(|desk| {
            let hits = desk.login_here();
            if hits.is_empty() {
                return desk.login_unknown();
            }
            desk.login_pick(
                hits,
                Box::new(|desk| {
                    desk.private.talk.finish = Finish::Key;
                    desk.login_spells(&format!("With the password and this key in one place there is one safeguard less. {SPELL}"));
                }),
            );
        }));
    }

    fn login_keep_key(&mut self, key: Secret) {
        if key.size() < 16 || code(&key, 0.0).is_none() {
            return self.private_over("That is not the key of an authenticator. The page shows it as a text next to the picture with the squares.");
        }
        if let Some(one) = self.login_now() {
            one.totp = key;
        }
        if self.login_store() {
            self.private_over("Saved. When this page wants a code, I fill it in.");
        }
    }
}
