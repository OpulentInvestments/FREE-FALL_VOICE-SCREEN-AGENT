//! The account of the plan: connecting this PC, credits, payments and promo codes, by voice and in the settings. What is asked at the office is
//! in the crate for the cloud.
//!
//! Nothing is paid in here. A page of Razorpay opens in the browser, and the user pays there. Who uses keys of their own has no account and no
//! limit: their use is only counted.

use crate::{
    Desk,
    plans::{self, BEHIND, Plan},
    store::Settings,
    world::{Office, Refused},
};
use chrono::{DateTime, Datelike, Local};
use serde_json::Value;
use xenode_cloud::{keys, office};
use xenode_mind::{
    mind::{bare, refused},
    numerals::numerals,
    spelling::characters,
};
use xenode_py::{
    Re,
    number::{grouped, round},
    re,
    text::Str,
};

/// Credits a day, after which only its name counts. 0: no limit.
pub const LIMITS: [i64; 4] = [0, 100, 250, 500];
/// Seconds for which it is waited for a yes in the browser, and for a payment.
const LINKING: f64 = 15.0 * 60.0;
const PAYING: f64 = 20.0 * 60.0;
/// Seconds in which the code may be said.
const CODE: f64 = 45.0;
const CLOSED: &str =
    "The Freefall plan is not open yet. You use keys of your own here, and there is no limit.";

const MY: &str = r"(?:(?:my|the|your|freefall) )*";

fn left() -> &'static Re {
    static ONE: std::sync::LazyLock<Re> = std::sync::LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?:please )?(?:(?:show|tell|check|read)(?: me)? )?(?:{MY}(?:credits?(?: balance| usage| left)?|usage)|(?:whats|what is) (?:left of )?{MY}(?:credits?(?: balance| usage| left)?|usage)|how (?:much|many) (?:credits?|usage) (?:(?:do|did|have) i|are|is|i)(?: (?:still|have|got|use|used|left|there))*|how much (?:have|did) i used?)(?: (?:left|today|this month|so far))*"
            ),
            "",
        )
    });
    &ONE
}

/// One thing that can be bought.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// "plan" or "pack"
    pub kind: &'static str,
    pub slug: String,
    pub name: String,
    pub rupees: f64,
    pub credits: f64,
}

#[derive(Default)]
pub struct Account {
    /// While it waits for a yes in the browser.
    key: String,
    pub code: String,
    pub url: String,
    until: f64,
    /// Until then the next words are a promo code.
    waits: f64,
    /// The credits before a payment page was opened.
    before: Option<f64>,
}

/// A code as it was said or typed: “Diwali fifty” is DIWALI50, and “D I W A L I five zero” as well.
pub fn code_of(text: &str) -> String {
    let text = re!(
        r"^\W*(?:(?:it|that|code|the code|promo code|the promo code|my code)(?: is|'s)?\b\W*)+",
        "i"
    )
    .sub("", text.bare());
    let (spelled, unknown) = characters(&text);
    let plain = if !spelled.is_empty() && unknown.is_empty() {
        spelled
    } else {
        numerals(&text)
    };
    let code = re!("[^A-Z0-9]").sub("", &plain.to_uppercase());
    code.chars().take(24).collect()
}

/// A date of the office, as it is said here: 25 January.
pub fn day(iso: &str) -> String {
    match DateTime::parse_from_rfc3339(iso) {
        Ok(when) => {
            let when = when.with_timezone(&Local);
            format!("{} {}", when.day(), when.format("%B"))
        }
        Err(_) => String::new(),
    }
}

pub fn count(number: f64, one: &str) -> String {
    let number = round(number);
    format!(
        "{} {one}{}",
        grouped(number),
        if number == 1 { "" } else { "s" }
    )
}

pub fn credits(number: f64) -> String {
    count(number, "credit")
}

pub fn spell(code: &str) -> String {
    match code.size() {
        8 => format!("{}-{}", code.head(4), code.tail(4)),
        _ => code.to_owned(),
    }
}

/// What this PC has used today or in this month, with whatever key. `today`: 2026-12-27.
pub fn used<'a>(s: &'a Settings, daily: bool, today: &str) -> &'a Value {
    let (period, date) = if daily {
        ("daily", today)
    } else {
        ("monthly", today.head(7))
    };
    let total = &s.get("cloud_usage")[period];
    if total["date"] == date {
        total
    } else {
        &Value::Null
    }
}

pub fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

/// The same in words: “34 minutes of speech and 412 questions to the AI”.
pub fn told(used: &Value) -> String {
    let speech = number(&used["speech"]);
    let asked = number(&used["requests"]);
    let spoken = if speech < 60.0 {
        format!("{} seconds", speech.round_ties_even())
    } else {
        count(speech / 60.0, "minute")
    };
    format!(
        "{spoken} of speech and {} to the AI",
        count(asked, "question")
    )
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

fn yes(value: &Value) -> bool {
    value.as_bool().unwrap_or(false)
}

impl Desk {
    // ---- what is known

    /// The last answer of the office, or nothing.
    pub fn known(&self) -> &Value {
        self.s.get("account")
    }

    pub fn connected(&self) -> bool {
        !office::key().is_empty()
    }

    /// Whether the credits of the account are used right now.
    pub fn pays(&self) -> bool {
        plans::chosen(&self.s) == Plan::Paid && self.connected()
    }

    /// The plan of the account, when it has one.
    pub fn subscribed(&self) -> Option<&Value> {
        Some(&self.known()["plan"]).filter(|plan| plan.is_object())
    }

    pub fn left(&self) -> f64 {
        if yes(&self.known()["unlimited"]) {
            f64::INFINITY
        } else {
            number(&self.known()["left"])
        }
    }

    /// The plans and the packs.
    pub fn offers(&self) -> Vec<Offer> {
        [("plan", "plans"), ("pack", "packs")]
            .into_iter()
            .flat_map(|(kind, some)| {
                let all = self.known()[some].as_array().into_iter().flatten();
                all.map(move |one| Offer {
                    kind,
                    slug: text(&one["slug"]).to_owned(),
                    name: text(&one["name"]).to_owned(),
                    rupees: number(&one["pricePaise"]) / 100.0,
                    credits: number(&one["credits"]),
                })
            })
            .collect()
    }

    /// Whether today more was used than the user wants for a day. Then only its name counts.
    pub fn over_the_day(&self) -> bool {
        let limit = self.s.number("day_limit");
        limit != 0.0 && number(&used(&self.s, true, &self.world.day())["credits"]) >= limit
    }

    /// All that a page shows of it: when this is still the same, the page is as well.
    pub(crate) fn account_state(&self) -> String {
        format!(
            "{} {} {} {}",
            self.known(),
            self.account.code,
            self.connected(),
            self.pays()
        )
    }

    pub fn have(&self) -> String {
        if yes(&self.known()["unlimited"]) {
            return "no limit".into();
        }
        format!("{} left", credits(number(&self.known()["left"]).max(0.0)))
    }

    /// How much is left and was used, in a few sentences.
    pub fn account_words(&self) -> String {
        let (s, known, today) = (&self.s, self.known(), self.world.day());
        if !self.pays() {
            let use_ = used(s, false, &today);
            let rupees = round(number(&use_["credits"]) * office::CREDIT);
            return format!(
                "You use keys of your own, so there is no limit. This month: {}, about {} rupees.",
                told(use_),
                grouped(rupees)
            );
        }
        if yes(&known["unlimited"]) {
            let month = told(used(s, false, &today));
            return format!("Your account has no limit. This month: {month}.");
        }
        let left = number(&known["left"]);
        let have = if left > 0.0 {
            format!("You have {} left.", credits(left))
        } else if left < -0.5 {
            format!(
                "Your credits are used up. {} more were used, and the next ones pay them back.",
                credits(-left)
            )
        } else {
            "Your credits are used up.".into()
        };
        let until = self
            .subscribed()
            .filter(|plan| !text(&plan["until"]).is_empty());
        let until = until.map_or(String::new(), |plan| {
            format!(
                " The {} plan {} on {}.",
                text(&plan["name"]),
                if yes(&plan["ends"]) {
                    "ends"
                } else {
                    "brings new ones"
                },
                day(text(&plan["until"]))
            )
        });
        format!("{have}{until} Today: {}.", told(used(s, true, &today)))
    }

    // ---- asking the office, beside the desk

    fn office(
        &mut self,
        ask: Office,
        quiet: bool,
        then: impl FnOnce(&mut Desk, Value) + Send + 'static,
    ) {
        let work = self.world.office(ask);
        self.aside(work, move |desk, found| {
            desk.office_said(found, quiet, then)
        });
    }

    fn office_said(
        &mut self,
        found: Result<Value, Refused>,
        quiet: bool,
        then: impl FnOnce(&mut Desk, Value),
    ) {
        match found {
            Ok(found) => then(self, found),
            Err(no)
                if no.code == "not_connected"
                    && self.account.key.is_empty()
                    && self.known().is_object() =>
            {
                self.s.put("account", Value::Null);
                self.save();
                self.say(
                    "This PC is not connected to your account any more. Say “connect my account”.",
                );
            }
            Err(no) if !quiet => self.say(&no.text),
            Err(_) => {}
        }
        self.account_changed();
    }

    pub fn account_refresh(&mut self) {
        if self.connected() {
            self.office(Office::Account(None), true, Desk::account_keep);
        }
    }

    /// Something was used just now: the number of credits is asked for soon, and sooner when there are only a few.
    pub fn account_used(&mut self) {
        if self.pays() && !self.waits("account.soon") {
            let soon = if self.left() < 150.0 { 40.0 } else { 300.0 };
            self.alarm("account.soon", soon, Desk::account_refresh);
        }
    }

    /// The newest answer of the office.
    fn account_keep(&mut self, found: Value) {
        let left = number(&found["left"]);
        let was = self.known()["left"].as_f64();
        let plan = number(&found["plan"]["credits"]);
        let unlimited = yes(&found["unlimited"]);
        self.s.put("account", found);
        if self.pays() && !unlimited {
            let few = (0.15 * if plan == 0.0 { 400.0 } else { plan }).max(60.0);
            let level = if left > few {
                0
            } else if left > 0.0 {
                1
            } else {
                2
            };
            if level as f64 > self.s.number("credits_told") {
                let told = if level == 1 {
                    format!(
                        "You have only {} left. Say “buy credits” when you want more.",
                        credits(left)
                    )
                } else {
                    "Your credits are used up. I go on for a moment, so that you can add some: say “buy credits”, or “I have a promo code”.".into()
                };
                self.say(&told);
            }
            self.s.put("credits_told", level);
        }
        if self
            .account
            .before
            .is_some_and(|before| left > before + 1.0)
        {
            self.account.before = None;
            self.calm("account.asking");
            self.say(&format!(
                "Thank you, the payment is there. You have {} now.",
                credits(left)
            ));
        }
        self.save();
        if self.pays() && was.is_some_and(|was| was <= 0.0) && left > 0.0 {
            self.listen_again(); // the ear had been refused, and would only try again in a minute
        }
    }

    // ---- connecting this PC

    pub fn connect_pc(&mut self) {
        if !plans::there() {
            return self.say(CLOSED);
        }
        if self.connected() {
            self.account_refresh();
            return self.say("This PC is connected to your account already.");
        }
        self.office(Office::Link, false, |desk, found| {
            let part = |n: usize| text(&found[n]).to_owned();
            let account = &mut desk.account;
            (account.key, account.code, account.url) = (part(0), part(1), part(2));
            account.until = desk.now + LINKING;
            desk.every("account.asking", 3.0, Desk::account_look);
            desk.account_open();
            let code = spell(&desk.account.code);
            desk.tell(
                &format!("Your browser opens a page. Sign in there. When it shows the code {code}, say “click connect this PC”."),
                500,
            );
        });
    }

    pub(crate) fn account_open(&mut self) {
        let url = self.account.url.clone();
        self.world.open(&url);
    }

    pub(crate) fn account_give_up(&mut self) {
        self.account = Account {
            until: self.account.until,
            waits: self.account.waits,
            ..Account::default()
        };
        self.calm("account.asking");
        self.account_changed();
    }

    /// Every few seconds: whether they have agreed in the browser, or paid.
    fn account_look(&mut self) {
        if self.now > self.account.until {
            let waited = !self.account.key.is_empty();
            self.account_give_up();
            if waited {
                self.say("The code is too old by now. Say “connect my account” to begin again.");
            }
        } else if self.account.key.is_empty() {
            self.account_refresh();
        } else {
            let mine = self.account.key.clone();
            self.office(
                Office::Account(Some(mine.clone())),
                true,
                move |desk, found| {
                    desk.account_agreed(&mine, found);
                },
            );
        }
    }

    fn account_agreed(&mut self, mine: &str, account: Value) {
        if mine != self.account.key {
            return; // given up, or it has been heard of already
        }
        if keys::save(BEHIND, &office::gate(), mine).is_err() {
            return self.say("Windows did not let me save that.");
        }
        self.account_give_up();
        self.s.put("credits_told", 0);
        let have = if yes(&account["unlimited"]) {
            "Your account has no limit.".into()
        } else {
            format!("You have {}.", credits(number(&account["left"])))
        };
        self.account_keep(account);
        if self.welcome_is_open() {
            // The welcome asks for everything else itself
            return self.say(&format!("This PC is connected. {have} Say “next”."));
        }
        if self.pays() {
            return self.say(&format!("This PC is connected. {have}"));
        }
        let own = plans::ready(&self.s, self.s.text("cloud_provider")) && self.allowed();
        let question = if own {
            "Shall I use them from now on, instead of your own key?".into()
        } else {
            format!(
                "{} Shall I work like that?",
                plans::what_goes(&self.s, BEHIND)
            )
        };
        self.question(&format!("This PC is connected. {have} {question}"), "", |desk, yes| {
            if yes {
                desk.use_plan(Plan::Paid, BEHIND);
                desk.say("Good, I use your credits now.");
            } else {
                desk.say("Okay. You can change that at any time in the settings, on the page AI model.");
            }
        });
    }

    pub fn account_leave(&mut self) {
        if !self.connected() {
            return self.say("This PC is not connected to an account.");
        }
        let question = if self.pays() {
            "Without the account I can only do simple things on this PC. Your credits stay in it. Shall I disconnect this PC?"
        } else {
            "Shall I disconnect this PC from your account?"
        };
        self.question(question, "", |desk, yes| {
            if !yes {
                return desk.say("Okay, it stays connected.");
            }
            desk.office(Office::Leave, false, |desk, _| {
                desk.s.put("account", Value::Null);
                desk.save();
                desk.mode_changed();
                desk.say("This PC is not connected any more.");
            });
        });
    }

    // ---- credits

    /// Says what has to come before credits. True when something does.
    fn account_missing(&mut self) -> bool {
        if !plans::there() {
            self.say(CLOSED);
        } else if !self.connected() {
            self.say("Connect this PC to your account first. Say “connect my account”.");
        } else {
            return false;
        }
        true
    }

    /// Opens the page on which this is paid.
    pub fn account_buy(&mut self, kind: &str, slug: &str) {
        if self.account_missing() {
            return;
        }
        let found = self
            .offers()
            .into_iter()
            .find(|one| (one.kind, one.slug.as_str()) == (kind, slug));
        let (name, rupees) = found.map_or((String::new(), 0.0), |one| (one.name, one.rupees));
        let month = if kind == "plan" { " each month" } else { "" };
        let told = format!(
            "Your browser opens the payment page: {name}, {} rupees{month}. Nothing is paid before you agree there. I tell you when the credits have come.",
            grouped(round(rupees))
        );
        let ask = match kind {
            "plan" => Office::Subscribe(slug.to_owned()),
            _ => Office::TopUp(slug.to_owned()),
        };
        self.office(ask, false, move |desk, url| {
            desk.account.url = text(&url).to_owned();
            desk.account.before = Some(number(&desk.known()["left"]));
            desk.account.until = desk.now + PAYING;
            desk.account_open();
            desk.every("account.asking", 10.0, Desk::account_look);
            desk.tell(&told, 500);
        });
    }

    pub fn account_cancel(&mut self) {
        if self.account_missing() {
            return;
        }
        let Some(plan) = self.subscribed() else {
            return self.say("You have no monthly plan.");
        };
        let (name, until) = (
            text(&plan["name"]).to_owned(),
            text(&plan["until"]).to_owned(),
        );
        if yes(&plan["ends"]) {
            return self.say(&format!(
                "Your {name} plan ends on {} already.",
                day(&until)
            ));
        }
        let question = format!(
            "Your Freefall {name} plan would end on {}, and nothing more would be charged. Shall I cancel it?",
            day(&until)
        );
        self.question(&question, "", move |desk, yes| {
            if !yes {
                return desk.say("Okay, the plan stays.");
            }
            desk.office(Office::Cancel, false, move |desk, found| {
                let until = match text(&found["until"]) {
                    "" => until,
                    other => other.to_owned(),
                };
                desk.say(&format!(
                    "Your {name} plan is cancelled. You keep your credits until {}, and nothing more is charged.",
                    day(&until)
                ));
                desk.account_refresh();
            });
        });
    }

    /// A promo code. Without one it asks for it.
    pub fn account_redeem(&mut self, said: &str) {
        if self.account_missing() {
            return;
        }
        let code = code_of(said);
        if code.is_empty() {
            self.account.waits = self.now + CODE;
            return self.say("What is the code? Say it, or spell it letter by letter.");
        }
        let work = self.world.office(Office::Redeem(code.clone()));
        self.aside(work, move |desk, found| {
            let found = found.map_err(|no| {
                let again = if no.code == "promo_invalid" {
                    " Say “redeem code” to try it again."
                } else {
                    ""
                };
                Refused::new(&format!("{code}: {}{again}", no.text), &no.code)
            });
            desk.office_said(found, false, move |desk, found| {
                desk.s.put("credits_told", 0);
                desk.say(&format!(
                    "The code {code} gave you {}. You have {} now.",
                    credits(number(&found["credits"])),
                    credits(number(&found["left"]).max(0.0))
                ));
                desk.account_refresh();
            });
        });
    }

    // ---- by voice

    /// It waits for a promo code.
    pub fn account_on(&self) -> bool {
        self.now < self.account.waits
    }

    pub(crate) fn account_stop(&mut self) {
        self.account.waits = 0.0;
    }

    /// Whether this was about credits, plans or codes.
    pub fn account_hear(&mut self, said: &str) -> bool {
        let key = bare(said);
        if self.account_on() {
            self.account.waits = 0.0;
            if refused(&key) {
                self.say("Okay.");
            } else {
                self.account_redeem(said);
            }
            return true;
        }
        if left().is(&key) {
            if self.pays() {
                self.office(Office::Account(None), false, |desk, found| {
                    desk.account_keep(found);
                    let words = desk.account_words();
                    desk.say(&words);
                });
            } else {
                let words = self.account_words();
                self.say(&words);
            }
            return true;
        }
        if !plans::there() {
            return false; // everything else is for a website or an app then
        }
        if re!(r"(?:please )?(?:(?:connect|link) (?:my (?:freefall )?account|(?:this pc|this computer|freefall) (?:to|with) my (?:freefall )?account)|(?:sign|log) ?in (?:to )?(?:my )?freefall(?: account)?)").is(&key) {
            self.connect_pc();
            return true;
        }
        if re!(r"(?:please )?(?:disconnect (?:my (?:freefall )?account|this pc|this computer)|(?:sign|log) ?out (?:of|from) (?:my )?freefall(?: account)?)").is(&key) {
            self.account_leave();
            return true;
        }
        let plain = said.squash();
        let code = re!(
            r"(?:please )?(?:redeem (?:the |my |a |this )?(?:freefall |promo(?:tion)? |gift )?code|i (?:have|got|have got) (?:a |the )?(?:freefall |promo(?:tion)? |freefall promo )code)(?: for (?:freefall|credits))?(?:(?: it)? is|:)?\b(.*)",
            "i"
        )
        .full(plain.strip(" .!?"));
        if let Some(found) = code
            // One for a shop, not for the app
            && !re!(r"\b(?:at|on|in|into|here|page|website|checkout|cart|order)\b", "i").has(&found[1])
        {
            self.account_redeem(&found[1]);
            return true;
        }
        if re!(
            r"(?:please )?(?:cancel|end|stop) my (?:freefall )?(?:plan|(?:freefall )subscription)"
        )
        .is(&key)
        {
            self.account_cancel();
            return true;
        }
        let offers = self.offers();
        let take = re!(r"(?:please )?(?:(?:upgrade|change|switch)(?: me| my (?:freefall )?plan)? to (?:the )?(?:freefall )?(\w+)(?: plan| subscription)?|(?:(?:i (?:want|would like|take)(?: to)? )?(?:buy|get|take|choose|start|subscribe to)(?: me)? |i (?:want|would like|take) )?(?:the )?(?:freefall )?(\w+) (?:plan|subscription))").full(&key);
        if let Some(found) = take {
            let name = if found[1].is_empty() {
                &found[2]
            } else {
                &found[1]
            };
            let plan = offers.iter().find(|one| {
                one.kind == "plan" && (name == one.slug || name == one.name.to_lowercase())
            });
            if let Some(one) = plan {
                self.account_buy("plan", &one.slug.clone());
                return true;
            }
        }
        let plain = bare(&numerals(said)).replace(',', "");
        let more = re!(r"(?:please )?(?:buy|get|add)(?: me)?(?: the)? (?:(\d{2,6}) (?:more |extra |freefall )?credits?|credits? for (?:rs |rupees )?(\d{2,6})(?: rupees| rs)?)").full(&plain);
        if let Some(found) = more {
            let wanted = |one: &&Offer| {
                let (said, worth) = if found[1].is_empty() {
                    (&found[2], one.rupees)
                } else {
                    (&found[1], one.credits)
                };
                one.kind == "pack" && said.parse::<f64>().is_ok_and(|said| said == worth)
            };
            if let Some(one) = offers.iter().find(wanted) {
                self.account_buy("pack", &one.slug.clone());
                return true;
            }
        }
        let buy = re!(
            r"(?:please )?(?:(?:i (?:want|need|would like)(?: to)? )?(?:buy|get|add|purchase|order|need)(?: me)?(?: (?:some|more|extra|new|freefall))* credits?|top ?up my (?:freefall )?(?:account|credits?)|recharge (?:my )?(?:freefall(?: account)?|credits?)|(?:show )?(?:me )?(?:the |your )?(?:freefall )(?:plans|prices)|(?:upgrade|change) my (?:freefall )?plan|(?:open|show) (?:me )?my (?:freefall )?plan)"
        );
        if !buy.is(&key) {
            return false;
        }
        if self.account_missing() {
            return true;
        }
        self.open_settings("Plan");
        if offers.is_empty() {
            self.tell("Nothing can be bought yet.", 600);
            return true;
        }
        let all: Vec<String> = offers
            .iter()
            .map(|one| {
                format!(
                    "{}, {} credits for {} rupees{}",
                    one.name,
                    grouped(round(one.credits)),
                    grouped(round(one.rupees)),
                    if one.kind == "plan" {
                        " each month"
                    } else {
                        ""
                    }
                )
            })
            .collect();
        self.tell(
            &format!("Here is what there is: {}. Say which one.", all.join(". ")),
            600,
        );
        true
    }
}
