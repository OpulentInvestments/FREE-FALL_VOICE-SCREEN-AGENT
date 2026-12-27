//! The settings: one window with a few short pages. All of it can be read out, switched and closed by voice as well.

use crate::{
    Desk,
    account::{LIMITS, Offer, day, number, spell, told, used},
    brain::Brain,
    plans,
    window::Page,
};
use serde_json::Value;
use xenode_cloud::office;
use xenode_float::Key;
use xenode_glass::colours;
use xenode_kit::{
    item::{
        Choice, Dot, Drop, Item, Line, Pick, Role, Switch, Words, below, button, row, short, words,
    },
    sheet::{Did, Sheet},
};
use xenode_memory::{self as memory, Kind, habits};
use xenode_mind::{called, styles, tongues};
use xenode_py::{
    number::{grouped, round},
    re,
    text::Str,
};

pub const PAGES: [(&str, char); 7] = [
    ("General", '\u{e713}'),
    ("AI model", '\u{e945}'),
    ("Plan", '\u{e8c7}'),
    ("Memory", '\u{e82d}'),
    ("Voice", '\u{e720}'),
    ("Safety", '\u{ea18}'),
    ("About", '\u{e946}'),
];
const LOOKS: [&str; 3] = ["system", "light", "dark"];
/// Of the answers.
const SIZES: [f64; 3] = [15.0, 19.0, 24.0];
/// Seconds of silence until it answers. 0: as it thinks best.
const PAUSES: [f64; 3] = [0.0, 1.5, 2.5];
/// Minutes that it listens without its name.
const RESTS: [i64; 4] = [1, 3, 10, 0];
const SHORTCUTS: [(&str, &str); 3] = [
    ("Type something", "Ctrl + Alt + F"),
    ("Stop everything at once", "Ctrl + Alt + X"),
    ("Stop the task", "Esc, twice"),
];
const AUTO: &str = "Automatic";
/// The wide part at the left side.
const SIDE: i32 = 186;

/// The shortcut for the microphone: press it, and then the new one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Recorder {
    #[default]
    Rests,
    Waits,
    /// Another program uses that one.
    Taken,
}

/// The state of the window.
pub struct State {
    pub now: usize,
    pub brain: Option<Brain>,
    /// The list of the languages is open.
    choosing: bool,
    /// A name or a tone in their own words is being written.
    naming: bool,
    wording: bool,
    recorder: Recorder,
    /// What stands in the field for a promo code, and what the page about the plan shows.
    promo: String,
    shows: String,
}

pub fn spoken_key(key: i64) -> String {
    let name = match char::from_u32(key as u32) {
        Some(' ') | None => "Space".into(),
        Some(letter) => letter.to_string(),
    };
    format!("Ctrl + Alt + {name}")
}

fn nearest(options: &[f64], value: f64) -> usize {
    let far = |n: &usize| (options[*n] - value).abs();
    let mut best = 0;
    for n in 1..options.len() {
        if far(&n) < far(&best) {
            best = n;
        }
    }
    best
}

fn pick(id: &str, name: &str, options: &[&str], now: usize) -> Item {
    Item::Pick(Pick {
        id: id.to_owned(),
        name: name.to_owned(),
        options: options.iter().map(|one| one.to_string()).collect(),
        now,
    })
}

fn drop(id: &str, name: &str, options: Vec<String>, now: usize) -> Item {
    Item::Drop(Drop {
        id: id.to_owned(),
        name: name.to_owned(),
        options,
        now: Some(now),
        writes: false,
        text: String::new(),
        hint: String::new(),
    })
}

fn line(id: &str, hint: &str, text: &str, name: &str) -> Item {
    Item::Line(Line {
        id: id.to_owned(),
        hint: hint.to_owned(),
        text: text.to_owned(),
        name: name.to_owned(),
        secret: false,
    })
}

fn small(text: &str) -> Item {
    words(text, Role::Small)
}

fn head(text: &str) -> Item {
    words(text, Role::Head)
}

fn group(rows: Vec<Item>) -> Item {
    Item::Group(rows)
}

/// A name with its first letter as a capital one, and the rest as small ones.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |one| {
        one.to_uppercase()
            .chain(letters.flat_map(char::to_lowercase))
            .collect()
    })
}

/// What has to be asked before a switch is turned by voice: the question, and what the answer may name.
pub fn warning(key: &str, on: bool) -> Option<&'static str> {
    match (key, on) {
        ("voice_replies", false) => Some("Then I only show what I say, my questions too."),
        ("startup" | "gemini_live_start", false) => {
            Some("Then somebody has to help you after a restart.")
        }
        ("startup", true) => Some("I would start by myself each time you sign in to Windows."),
        _ => None,
    }
}

impl State {
    pub fn new(page: usize) -> State {
        State {
            now: page.min(PAGES.len() - 1),
            brain: None,
            choosing: false,
            naming: false,
            wording: false,
            recorder: Recorder::Rests,
            promo: String::new(),
            shows: String::new(),
        }
    }

    pub fn name(&self) -> &'static str {
        PAGES[self.now].0
    }
}

impl Desk {
    pub(crate) fn settings(&mut self) -> Option<&mut State> {
        match &mut self.window.as_mut()?.page {
            Page::Settings(state) => Some(state),
            _ => None,
        }
    }

    /// Change one setting, with all that hangs on it.
    pub fn update(&mut self, key: &str, value: impl Into<Value>) {
        let value = value.into();
        if key == "startup" && self.world.start(value.as_bool().unwrap_or(false)).is_err() {
            return self.note("Windows did not let me change that.", "err", true);
        }
        let off = value == Value::Bool(false);
        if key == "drawing" && off {
            self.float.clear();
        }
        if key == "activity_log" && off {
            self.write_log("SET", "the log is switched off", "");
        }
        self.s.put(key, value.clone());
        self.save();
        if key == "called" {
            self.called = called::Called::new(value.as_str().unwrap_or(""));
        }
        let shown = match &value {
            Value::String(text) => text.head(40).to_owned(),
            Value::Bool(on) => if *on { "True" } else { "False" }.to_owned(),
            other => other.to_string(),
        };
        self.write_log("SET", "", &format!("{key} = {shown}"));
        if matches!(key, "colors" | "look") {
            self.wear();
        }
        if matches!(key, "voice_replies" | "caption_size") {
            self.tune();
        }
        if matches!(
            key,
            "pause" | "speech" | "speech_auto" | "called" | "ear_far" | "ear_server"
        ) {
            self.listen_again();
        }
        if matches!(
            key,
            "private" | "allow_drive" | "gemini_auto_drive" | "redact_typing"
        ) || key.ends_with("_direct_tasks")
        {
            self.pending = None;
            self.mode_changed();
        }
        self.redo();
    }

    /// The language that the user speaks, or "auto".
    pub(crate) fn speak(&mut self, code: &str) {
        if code == "auto" {
            return self.update("speech_auto", true);
        }
        let now = self.any_language();
        self.s.put("speech_auto", false);
        if now || code != tongues::code(self.s.text("speech")) {
            self.update("speech", code);
        }
    }

    // ---- what is on the window

    pub(crate) fn settings_items(&self, state: &State) -> Item {
        let mut left = vec![(
            Item::Words(Words {
                text: "Settings".into(),
                role: Role::Head,
                wrap: true,
                air: [10, 0, 0, 12],
                ..Words::default()
            }),
            0,
        )];
        for (n, (title, sign)) in PAGES.into_iter().enumerate() {
            let page = xenode_kit::item::Page {
                id: format!("page/{n}"),
                title: title.to_owned(),
                sign,
                on: n == state.now,
            };
            left.push((page.into(), 0));
        }
        left.push((Item::Stretch(1), 0));
        let mut all = vec![Item::Words(Words {
            text: state.name().into(),
            role: Role::Title,
            wrap: true,
            air: [2, 0, 40, 4],
            ..Words::default()
        })];
        all.extend(match state.now {
            0 => self.page_general(),
            1 => state
                .brain
                .as_ref()
                .map(|one| self.brain_items(one))
                .into_iter()
                .collect(),
            2 => self.page_plan(state),
            3 => self.page_memory(),
            4 => self.page_voice(state),
            5 => self.page_safety(),
            _ => self.page_about(),
        });
        all.push(Item::Stretch(1));
        let content = Item::Column {
            gap: 12,
            air: [26, 22, 26, 22],
            items: all.into_iter().map(|one| (one, 0)).collect(),
        };
        let left = Item::Column {
            gap: 3,
            air: [12, 20, 12, 14],
            items: left,
        };
        let right = Item::Column {
            gap: 0,
            air: [0, 0, 4, 6],
            items: vec![(Item::Scroll(Box::new(content)), 0)],
        };
        Item::Across {
            gap: 0,
            items: vec![(Item::Wide(SIDE, Box::new(left)), 0), (right, 1)],
        }
    }

    fn switch(&self, key: &str, title: &str, detail: &str, otherwise: bool) -> Item {
        Item::Switch(Switch {
            id: format!("set/{key}"),
            title: title.to_owned(),
            detail: detail.to_owned(),
            on: self.s.on_or(key, otherwise),
        })
    }

    fn page_general(&self) -> Vec<Item> {
        let s = &self.s;
        let names: Vec<&str> = colours::SETS.iter().map(|one| one.name).collect();
        let half = names.len().div_ceil(2);
        let dots = names.chunks(half).enumerate().map(|(n, some)| {
            let some = some.iter().map(|name| {
                let dot = Dot {
                    id: format!("dot{n}/{name}"),
                    set: name.to_string(),
                    on: self.theme.set == *name,
                };
                (dot.into(), 0)
            });
            let items = some.chain([(Item::Stretch(1), 0)]).collect();
            (Item::Across { gap: 10, items }, 0)
        });
        let dots = Item::Column {
            gap: 2,
            air: [0; 4],
            items: dots.collect(),
        };
        let look = LOOKS
            .iter()
            .position(|one| *one == s.text("look"))
            .unwrap_or(0);
        let size = nearest(&SIZES, s.number_or("caption_size", 15.0));
        vec![
            group(vec![
                row(
                    "Look",
                    "",
                    vec![pick(
                        "look",
                        "Look",
                        &["Like Windows", "Light", "Dark"],
                        look,
                    )],
                )
                .into(),
                below(
                    "Colour",
                    "For the blossom, buttons and switches.",
                    vec![(dots, 0)],
                )
                .into(),
                row(
                    "Size of the answers",
                    "",
                    vec![pick(
                        "size",
                        "Size of the answers",
                        &["Small", "Medium", "Large"],
                        size,
                    )],
                )
                .into(),
            ]),
            group(vec![
                self.switch(
                    "startup",
                    "Open Freefall when I sign in to Windows",
                    "",
                    false,
                ),
                self.switch(
                    "gemini_live_start",
                    "Listen as soon as Freefall opens",
                    "",
                    false,
                ),
                if self.world.reads() {
                    self.switch(
                        "reflexes",
                        "Quick reflexes",
                        "Games and other quick things: your AI writes a small program, and this PC runs it at once.",
                        true,
                    )
                } else {
                    row(
                        "Quick reflexes",
                        "For games and other quick things. They need a part that is not in this installation.",
                        vec![],
                    )
                    .into()
                },
            ]),
        ]
    }

    /// Credits, payments and codes. With keys of one's own there is only what was used.
    fn page_plan(&self, state: &State) -> Vec<Item> {
        let (s, known, pays) = (&self.s, self.known(), self.pays());
        let plan = self.subscribed();
        let left = number(&known["left"]);
        let yes = |value: &Value| value.as_bool() == Some(true);
        let text = |value: &Value| value.as_str().unwrap_or("").to_owned();
        let connected = self.connected();
        let mut all = Vec::new();
        if !self.account.code.is_empty() {
            let detail = format!(
                "Sign in there. When it shows the code {}, press “Connect this PC” there.",
                spell(&self.account.code)
            );
            all.push(group(vec![
                row(
                    "Waiting for your browser",
                    &detail,
                    vec![
                        button("plan/open", "Open the page again").into(),
                        button("plan/give up", "Give up").quiet().into(),
                    ],
                )
                .into(),
            ]));
        } else if connected {
            let until = plan
                .map(|plan| text(&plan["until"]))
                .filter(|one| !one.is_empty());
            let detail = if yes(&known["unlimited"]) {
                "Your account has no limit.".into()
            } else if left < -0.5 {
                format!(
                    "{} more were used. The next credits pay them back first.",
                    grouped(round(-left))
                )
            } else if let (Some(plan), Some(until)) = (plan, until) {
                let how = if yes(&plan["ends"]) {
                    "ends"
                } else {
                    "brings new ones"
                };
                format!("The {} plan {how} on {}.", text(&plan["name"]), day(&until))
            } else {
                String::new()
            };
            let mut have = row(&capital(&self.have()), &detail, vec![]);
            let grants = known["grants"].as_array().into_iter().flatten();
            let every: f64 = grants.map(|one| number(&one["credits"])).sum();
            if every != 0.0 && !yes(&known["unlimited"]) {
                have.more.push(Item::Gauge((left / every).clamp(0.0, 1.0)));
            }
            let promo = line("promo", "For example: DIWALI50", &state.promo, "Promo code");
            all.push(group(vec![
                have.into(),
                below(
                    "Promo code",
                    "It adds credits to your account, once.",
                    vec![(promo, 1), (button("plan/redeem", "Redeem").into(), 0)],
                )
                .into(),
            ]));
        } else if plans::there() {
            all.push(group(vec![
                row(
                    "Freefall plan",
                    "An account with credits for speech and AI, instead of keys of your own. New accounts begin with free credits.",
                    vec![button("plan/connect", "Connect my account").into()],
                )
                .into(),
            ]));
        } else if office::offered() {
            all.push(group(vec![
                row(
                    "Freefall plan",
                    "Not open yet: FREEFALL_OFFICE and FREEFALL_GATE are missing in the file .env.local.",
                    vec![],
                )
                .into(),
            ]));
        }
        let offers = self.offers();
        if connected && !offers.is_empty() {
            let one = |offer: &Offer| -> Item {
                let rupees = grouped(round(offer.rupees));
                let detail = if offer.kind == "plan" {
                    format!(
                        "₹{rupees} each month for {} credits. They end with the month.",
                        grouped(round(offer.credits))
                    )
                } else {
                    format!("₹{rupees}, once. They stay until you have used them.")
                };
                let mine = offer.kind == "plan"
                    && plan.is_some_and(|plan| {
                        plan["slug"] == offer.slug.as_str() && !yes(&plan["ends"])
                    });
                let thing = if mine {
                    short("Your plan", Role::Small)
                } else {
                    let id = format!("buy/{}/{}", offer.kind, offer.slug);
                    button(&id, "Choose")
                        .about(&format!("Choose {}", offer.name))
                        .into()
                };
                row(&offer.name, &detail, vec![thing]).into()
            };
            all.push(head("Add credits"));
            all.push(group(offers.iter().map(one).collect()));
        }
        if !pays {
            all.push(group(vec![
                row(
                    "You use keys of your own",
                    "There is no limit. What you use is only counted here, and your providers charge you for it.",
                    vec![],
                )
                .into(),
            ]));
        }
        let today = self.world.day();
        let much = |daily: bool| {
            let used = used(s, daily, &today);
            let spent = number(&used["credits"]);
            if pays {
                format!("{} · {} credits", told(used), grouped(round(spent)))
            } else {
                format!(
                    "{} · about ₹{}",
                    told(used),
                    grouped(round(spent * office::CREDIT))
                )
            }
        };
        let limits: Vec<String> = LIMITS
            .iter()
            .map(|one| match (*one, pays) {
                (0, _) => "No limit".into(),
                (one, true) => format!("{one} credits"),
                (one, false) => format!("₹{}", round(one as f64 * office::CREDIT)),
            })
            .collect();
        let limits: Vec<&str> = limits.iter().map(String::as_str).collect();
        let limit = LIMITS
            .iter()
            .position(|one| s.get("day_limit").as_i64() == Some(*one))
            .unwrap_or(0);
        all.push(group(vec![
            row("Today", &much(true), vec![]).into(),
            row("This month", &much(false), vec![]).into(),
            below(
                "Most for one day",
                &format!(
                    "After that I only react to “Hey {}” until midnight, so that nothing is used by mistake.",
                    self.called.now()
                ),
                vec![(pick("day", "Most for one day", &limits, limit), 0)],
            )
            .into(),
        ]));
        if connected {
            let mut rows = Vec::new();
            if let Some(plan) = plan.filter(|plan| !yes(&plan["ends"])) {
                rows.push(
                    row(
                        &format!("{} plan", text(&plan["name"])),
                        "You keep your credits until the end of the month that is paid.",
                        vec![button("plan/cancel", "Cancel my plan").quiet().into()],
                    )
                    .into(),
                );
            }
            let name = text(&known["name"]);
            rows.push(
                row(
                    if name.is_empty() {
                        "Your account"
                    } else {
                        &name
                    },
                    &text(&known["email"]),
                    vec![button("plan/leave", "Disconnect this PC").quiet().into()],
                )
                .into(),
            );
            all.push(group(rows));
        }
        all
    }

    /// What the app knows about the user: all of it can be read here, added to and taken away.
    fn page_memory(&self) -> Vec<Item> {
        let data = memory::load();
        let mut all = vec![
            small(
                "Tell Freefall your name and how you like things: here, or by voice at any time. It knows this in every task.",
            ),
            group(vec![
                below(
                    "Add something",
                    "",
                    vec![
                        (line("fact", "My name is …", "", "Something to remember"), 1),
                        (button("memory/keep", "Add").into(), 0),
                    ],
                )
                .into(),
                self.switch(
                    "learn",
                    "Freefall may note things by itself",
                    "What helps you the next time, such as the site you always use.",
                    true,
                ),
            ]),
        ];
        for (title, some) in [
            ("You have told it", &data.facts),
            ("Noted by itself", &data.learned),
        ] {
            if !some.is_empty() {
                all.push(head(title));
                let one = |one: &String| -> Item {
                    let forget = button(&format!("forget/{one}"), "Forget")
                        .quiet()
                        .about(&format!("Forget: {one}"));
                    row(one, "", vec![forget.into()]).into()
                };
                all.push(group(some.iter().rev().map(one).collect()));
            }
        }
        if data.facts.is_empty() && data.learned.is_empty() {
            all.push(small("Nothing is remembered yet."));
        }
        all.push(small("It is kept in a file on this PC and goes to your AI model with your requests. Passwords, codes and bank details are never kept."));
        let moves = moves();
        if !moves.is_empty() {
            all.push(head("Can do by heart"));
            let one = |(n, one): (usize, &Value)| -> Item {
                let what = one["what"].as_str().unwrap_or("");
                let title = re!(r" - (?:Guest - |Personal - |Profile [0-9]+ - )?[^-]*$")
                    .sub("", one["title"].as_str().unwrap_or(""));
                let runs = one["runs"].as_i64().unwrap_or(1);
                let detail = format!(
                    "{} · {runs} time{}",
                    title.head(60),
                    if runs == 1 { "" } else { "s" }
                );
                let first: String = what.chars().take(1).flat_map(char::to_uppercase).collect();
                let forget = button(&format!("unlearn/{n}"), "Forget")
                    .quiet()
                    .about(&format!("Forget how to {what}"));
                row(
                    &format!("{first}{}", what.tail(1)),
                    detail.strip(" ·"),
                    vec![forget.into()],
                )
                .into()
            };
            all.push(group(moves.iter().enumerate().map(one).collect()));
            all.push(small("Quick things that worked once begin at once the next time, without a question to your AI."));
        }
        all
    }

    fn page_voice(&self, state: &State) -> Vec<Item> {
        let s = &self.s;
        let (both, now, far) = (
            self.world.speech_model(),
            tongues::code(s.text("speech")),
            !self.far().is_empty(),
        );
        let name = if self.any_language() {
            AUTO.to_owned()
        } else {
            let (name, own) = tongues::names(now).unwrap_or(("English", "English"));
            if name == own {
                name.to_owned()
            } else {
                format!("{name} · {own}")
            }
        };
        let server = s.text("ear_server");
        let (paid, plan) = (
            matches!(server, "sarvam" | office::NAME),
            server == office::NAME,
        );
        let mine = self.called.name();
        let recorder = match state.recorder {
            Recorder::Rests => spoken_key(s.number_or("talk_key", 32.0) as i64),
            Recorder::Waits => "Press Ctrl + Alt and a letter".into(),
            Recorder::Taken => "Another program uses that one".into(),
        };
        let mut rows: Vec<Item> = vec![
            row(
                "Microphone on and off",
                "",
                vec![button("voice/key", &recorder).about("Change the shortcut for the microphone").into()],
            )
            .into(),
            row(
                "What I call Freefall",
                &format!(
                    "Say “Hey {}” to wake it up, or to make clear that you mean it. “Freefall” always works too.",
                    if mine.is_empty() { "Ada" } else { mine }
                ),
                vec![self.calls(state)],
            )
            .into(),
        ];
        if state.naming {
            let own = if called::EASY.contains(&mine) {
                ""
            } else {
                mine
            };
            rows.push(
                below(
                    "Another name",
                    "One or two words with at least two syllables. Everyday words such as “okay” would wake it all the time.",
                    vec![
                        (line("name", "For example: Chitti", own, "The name for Freefall"), 1),
                        (button("voice/name", "Keep").into(), 0),
                    ],
                )
                .into(),
            );
        }
        rows.push(
            row(
                "I speak",
                if both || far {
                    "English works in every language, also in the same sentence."
                } else {
                    "The speech model is not on this PC yet. It has 1.4 GB and is not in this installation."
                },
                vec![button("voice/languages", &name).about("Change the language that I speak").into()],
            )
            .into(),
        );
        if both && !server.is_empty() {
            let how = if plan {
                "The service works on every PC. A minute of speech takes about 5 credits."
            } else if paid {
                "Sarvam works on every PC and costs about 30 rupees for each hour of speech."
            } else {
                "This PC is faster when it has a strong graphics card. The server works on every PC."
            };
            rows.push(
                row(
                    "Who understands my voice",
                    &format!("{how} Passwords are always understood on this PC."),
                    vec![pick(
                        "ear",
                        "Who understands my voice",
                        &["This PC", if paid { "Sarvam" } else { "Server" }],
                        s.on("ear_far") as usize,
                    )],
                )
                .into(),
            );
        }
        if far {
            let rest = s.get("rest_after").as_i64().unwrap_or(3);
            rows.push(
                row(
                    "Listen without my name",
                    &format!(
                        "After this time without a request I only react to “Hey {}”. So a television or other people cost nothing.",
                        self.called.now()
                    ),
                    vec![pick(
                        "rest",
                        "Listen without my name",
                        &["1 min", "3 min", "10 min", "Always"],
                        RESTS.iter().position(|one| *one == rest).unwrap_or(1),
                    )],
                )
                .into(),
            );
        }
        rows.push(
            row(
                "How long I may pause",
                "Freefall waits this long before it answers.",
                vec![pick(
                    "pause",
                    "How long I may pause",
                    &["Short", "Normal", "Long"],
                    nearest(&PAUSES, s.number("pause")),
                )],
            )
            .into(),
        );
        rows.extend([
            self.switch(
                "clean_sound",
                "Leave out the sound of this PC",
                "Music, films and voices from your speakers are taken out of what the microphone hears.",
                true,
            ),
            self.switch(
                "head_start",
                "Begin while I am still speaking",
                "“Open YouTube and …”: it opens before you have finished.",
                true,
            ),
            self.switch("voice_replies", "Read the answers aloud", "Otherwise they are only shown.", false),
        ]);
        let mut all = vec![group(rows)];
        if state.choosing {
            all.push(self.all_languages(now));
        }
        all.push(group(vec![
            row(
                "Messages I send",
                "How Freefall types your replies in WhatsApp and other chats. Tanglish is Tamil in English letters. You can always ask for another way: “tell him in English …”.",
                vec![self.writes("types_in", "Messages are typed in", now)],
            )
            .into(),
            row(
                "Answers to me",
                "How Freefall writes to you. Its few fixed phrases, such as “Volume 40 percent”, stay English.",
                vec![self.writes("answers_in", "Answers are written in", now)],
            )
            .into(),
        ]));
        let wording = state.wording || s.text("tone").starts_with(styles::MINE);
        let mut tones = vec![
            row(
                "Tone of the answers",
                "How Freefall talks to you. What it does and what it writes to others stays the same.",
                vec![self.tones(wording)],
            )
            .into(),
        ];
        if wording {
            let own = s.text("tone").strip_prefix(styles::MINE).unwrap_or("");
            tones.push(
                below(
                    "In your own words",
                    "",
                    vec![
                        (
                            line(
                                "tone",
                                "For example: call me boss, one sentence at most",
                                own,
                                "How Freefall should talk to you",
                            ),
                            1,
                        ),
                        (button("voice/tone", "Keep").into(), 0),
                    ],
                )
                .into(),
            );
        }
        all.push(group(tones));
        let here = " When Freefall asks for a password or a code, and while it sleeps, this PC listens by itself.";
        all.push(small(&if !far {
            "Your voice stays on this PC. A speech model on your graphics card writes down what you say, and only the words go on.".to_owned()
        } else if paid {
            format!(
                "Your voice goes {}to Sarvam AI in India while you talk, encrypted. What they keep is written in their terms.{here}",
                if plan { "through our server " } else { "" }
            )
        } else {
            format!("Your voice goes to the speech server while you talk, encrypted, and only the words come back. Nothing is kept there.{here}")
        }));
        if both || far && !paid {
            // Its license wants this where the user sees it
            all.push(small(
                "Speech: Built with Indic-Transcribe-Flex from Bodhan AI / AI4Bharat.",
            ));
        }
        all
    }

    /// The names in the list: a few that are heard well, the user's own one. "" is the first name.
    fn names(&self) -> Vec<String> {
        let mut all = vec![String::new()];
        all.extend(called::EASY.iter().map(|one| one.to_string()));
        let mine = self.called.name().to_owned();
        if !all.contains(&mine) {
            all.push(mine);
        }
        all
    }

    fn calls(&self, state: &State) -> Item {
        let names = self.names();
        let now = if state.naming {
            names.len()
        } else {
            names
                .iter()
                .position(|one| one == self.called.name())
                .unwrap_or(0)
        };
        let shown = |name: &String| {
            if name.is_empty() {
                "Only Freefall".into()
            } else {
                format!("Hey {name}")
            }
        };
        let options = names
            .iter()
            .map(shown)
            .chain(["Another name…".into()])
            .collect();
        drop("calls", "What I call Freefall", options, now)
    }

    fn tones(&self, wording: bool) -> Item {
        let now = styles::TONES
            .iter()
            .position(|one| one.0 == self.s.text("tone"));
        let names = styles::TONES.iter().map(|one| one.1[0].to_owned());
        drop(
            "tones",
            "Tone of the answers",
            names.chain(["My own words…".into()]).collect(),
            if wording {
                styles::TONES.len()
            } else {
                now.unwrap_or(0)
            },
        )
    }

    /// The list of the ways to write: Tanglish, Hinglish, English.
    fn writes(&self, key: &str, title: &str, spoken: &str) -> Item {
        let all = styles::choices(spoken);
        let now = all
            .iter()
            .position(|one| one.0 == self.s.text(key))
            .unwrap_or(0);
        drop(
            &format!("writes/{key}"),
            title,
            all.into_iter().map(|one| one.1).collect(),
            now,
        )
    }

    fn all_languages(&self, now: &str) -> Item {
        let auto = ("auto", AUTO, "Every Indian language and English");
        let all = tongues::LANGUAGES
            .iter()
            .map(|(code, names)| (*code, names[0], names[1]));
        let now = if self.any_language() { "auto" } else { now };
        let auto = self.pays_for_the_ear().then_some(auto);
        let items = auto.into_iter().chain(all);
        let one = |(code, name, own): (&str, &str, &str)| {
            Item::Choice(Choice {
                id: format!("speak:{code}"),
                title: name.to_owned(),
                detail: if own == name {
                    "Only English letters"
                } else {
                    own
                }
                .to_owned(),
                note: String::new(),
                on: code == now,
                name: format!("{name}, {own}"),
            })
        };
        Item::Grid {
            columns: 3,
            gap: 8,
            items: items.map(one).collect(),
        }
    }

    fn page_safety(&self) -> Vec<Item> {
        let s = &self.s;
        let provider = if s.text("cloud_provider").is_empty() {
            "local"
        } else {
            s.text("cloud_provider")
        };
        vec![
            group(vec![
                self.switch(
                    "ask_first",
                    "Ask before sending, paying and deleting",
                    "Otherwise what you asked for is done at once.",
                    false,
                ),
                row(
                    "When I move the mouse",
                    "",
                    vec![pick(
                        "takeover",
                        "When I move the mouse",
                        &["Freefall waits", "Freefall stops"],
                        (s.text("takeover") == "stop") as usize,
                    )],
                )
                .into(),
                self.switch(
                    "drawing",
                    "Let Freefall draw on my screen",
                    "“Clear the screen” takes everything away again.",
                    true,
                ),
            ]),
            group(
                SHORTCUTS
                    .iter()
                    .map(|(title, keys)| row(title, "", vec![short(keys, Role::Small)]).into())
                    .collect(),
            ),
            group(vec![
                self.switch(
                    "activity_log",
                    "Keep a log of what Freefall does",
                    "What you said, what the AI answered and what came of it. It helps to find mistakes.",
                    true,
                ),
                row(
                    "The log",
                    "It stays on this PC. Passwords, codes, sound and pictures are never in it.",
                    vec![
                        button("log/show", "Open folder").into(),
                        button("log/clear", "Delete the log").quiet().into(),
                    ],
                )
                .into(),
            ]),
            head("What leaves this PC"),
            small(&format!(
                "{} Letters, codes and passwords that you read out are typed on this PC and sent to nobody.",
                plans::what_goes(s, provider)
            )),
        ]
    }

    fn about_items(&self) -> Vec<Item> {
        let one = |title: &str, detail: &str, thing: xenode_kit::item::Button| -> Item {
            row(title, detail, vec![thing.into()]).into()
        };
        vec![
            group(vec![
                one(
                    "What can I say?",
                    "The whole list on your screen, for a minute.",
                    button("about/list", "Show"),
                ),
                one(
                    "Welcome",
                    "Go through the first steps again.",
                    button("about/again", "Start again"),
                ),
                one(
                    "Something is wrong?",
                    "The last messages of Freefall, without anything private.",
                    button("about/copy", "Copy").about("Copy the diagnostics"),
                ),
                one("Quit Freefall", "", button("about/quit", "Quit")),
            ]),
            small("Freefall for Windows · Xenode Labs"),
        ]
    }

    /// The rows about the old app come before the last line, when there is one.
    fn page_about(&self) -> Vec<Item> {
        let mut all = self.about_items();
        let last = all.len() - 1;
        all.splice(last..last, self.old_items());
        all
    }

    // ---- what the user does

    /// Another page, or the same one anew from its beginning.
    pub(crate) fn settings_page(&mut self, n: usize) {
        let shows = self.account_state();
        if n == 0
            && let Ok(on) = self.world.starts()
        {
            self.s.put("startup", on); // Windows decides, not what was chosen here once
        }
        let brain = (n == 1).then(|| self.new_brain(true));
        let Some(state) = self.settings() else { return };
        (state.now, state.recorder, state.shows, state.brain) = (n, Recorder::Rests, shows, brain);
        self.forget_typed("");
        if n == 1 {
            self.brain_fill();
        }
        if PAGES[n].0 == crate::moving::PAGE {
            self.look_for_old();
        }
        self.redo();
        if let Some(window) = &mut self.window {
            window.sheet.scroll = 0;
        }
    }

    pub(crate) fn settings_turned(&mut self, n: usize) {
        if let Some(state) = self.settings() {
            (state.choosing, state.naming, state.wording) = (false, false, false);
            self.settings_page(n);
        }
    }

    pub(crate) fn settings_did(&mut self, did: Did) {
        match did {
            Did::Press(id) => self.settings_pressed(&id),
            Did::Turn(id, on) => {
                if let Some(key) = id.strip_prefix("set/") {
                    let key = key.to_owned();
                    self.update(&key, on);
                }
            }
            Did::Pick(id, n) => self.settings_picked(&id, n),
            Did::Type(id, text) => {
                if id == "promo"
                    && let Some(state) = self.settings()
                {
                    state.promo = text;
                }
            }
            Did::Enter(id) if id.starts_with("ai/") => self.brain_filled(&id[3..], true),
            Did::Leave(id) if id.starts_with("ai/") => self.brain_filled(&id[3..], false),
            Did::Enter(id) => match id.as_str() {
                "promo" => self.settings_pressed("plan/redeem"),
                "fact" => self.settings_pressed("memory/keep"),
                "name" => self.settings_pressed("voice/name"),
                "tone" => self.settings_pressed("voice/tone"),
                _ => {}
            },
            Did::Key(key) => self.settings_key(key),
            _ => {}
        }
    }

    fn settings_pressed(&mut self, id: &str) {
        let (kind, rest) = id.split_once(['/', ':']).unwrap_or((id, ""));
        let rest = rest.to_owned();
        match (kind, rest.as_str()) {
            ("page", n) => self.settings_turned(n.parse().unwrap_or(0)),
            ("dot0" | "dot1", name) => self.update("colors", name),
            ("ai", id) => self.brain_pressed(id),
            ("plan", "open") => self.account_open(),
            ("plan", "give up") => self.account_give_up(),
            ("plan", "connect") => self.connect_pc(),
            ("plan", "cancel") => self.account_cancel(),
            ("plan", "leave") => self.account_leave(),
            ("plan", "redeem") => {
                let code = self.settings().map(|one| std::mem::take(&mut one.promo)).unwrap_or_default();
                self.write_line("promo", "");
                if !code.bare().is_empty() {
                    self.account_redeem(code.bare());
                }
                self.redo();
            }
            ("buy", what) => {
                let (kind, slug) = what.split_once('/').unwrap_or((what, ""));
                self.account_buy(kind, slug);
            }
            ("memory", "keep") => {
                let text = self.typed("fact");
                if !text.bare().is_empty() {
                    let why = memory::add(Kind::Fact, &[text.bare()]);
                    if why.is_empty() {
                        self.settings_page(3);
                    } else {
                        self.say(&why);
                    }
                }
            }
            ("forget", fact) => {
                if memory::clear(&[(Kind::Fact, fact.to_owned())]).is_none() {
                    self.say(memory::LOCKED);
                } else {
                    self.settings_page(3);
                }
            }
            ("unlearn", n) => {
                if let Some(one) = n.parse::<usize>().ok().and_then(|n| moves().into_iter().nth(n)) {
                    let part = |name: &str| one[name].as_str().unwrap_or("").to_owned();
                    habits::drop(&part("place"), &part("code"));
                    self.settings_page(3);
                }
            }
            ("voice", "key") => self.record(Recorder::Waits),
            ("voice", "name") => self.keep_name(),
            ("voice", "tone") => self.keep_tone(),
            ("voice", "languages") => {
                if let Some(state) = self.settings() {
                    state.choosing = !state.choosing;
                    self.settings_page(4);
                }
            }
            ("speak", code) => {
                self.speak(code);
                self.settings_pressed("voice/languages");
            }
            ("log", "show") => {
                let folder = crate::log::folder();
                _ = std::fs::create_dir_all(&folder);
                self.world.open(&folder.to_string_lossy());
            }
            ("log", "clear") => {
                self.clear_log();
                self.say("The log is deleted.");
            }
            ("old", what) => self.old_pressed(what),
            ("about", "list") => self.show_list(),
            ("about", "again") => {
                self.close_window();
                self.after(0.0, Desk::begin_setup);
            }
            ("about", "copy") => {
                let text = self.diagnostics();
                self.float.stage.copy(&text);
                self.tell_window("Copied.");
            }
            ("about", "quit") => self.question(
                "When I am closed I cannot hear you, and somebody has to start me again. Shall I really close?",
                "",
                |desk, yes| {
                    if yes {
                        desk.quit();
                    }
                },
            ),
            _ => {}
        }
    }

    fn settings_picked(&mut self, id: &str, n: usize) {
        match id {
            "look" => self.update("look", LOOKS[n.min(2)]),
            "size" => self.update("caption_size", SIZES[n.min(2)] as i64),
            "day" => self.update("day_limit", LIMITS[n.min(3)]),
            "ear" => self.update("ear_far", n == 1),
            "rest" => self.update("rest_after", RESTS[n.min(3)]),
            "pause" => match PAUSES[n.min(2)] {
                0.0 => self.update("pause", 0),
                some => self.update("pause", some),
            },
            "takeover" => self.update("takeover", ["pause", "stop"][n.min(1)]),
            "calls" => {
                let name = self.names().get(n).cloned();
                if let Some(state) = self.settings() {
                    state.naming = name.is_none();
                }
                match name {
                    Some(name) if name != self.called.name() => self.update("called", name),
                    _ => {}
                }
                self.again_here();
            }
            "tones" => {
                let tone = styles::TONES.get(n).map(|one| one.0);
                if let Some(state) = self.settings() {
                    state.wording = tone.is_none();
                }
                if let Some(tone) = tone {
                    self.update("tone", tone);
                }
                self.again_here();
            }
            _ => {
                if let Some(id) = id.strip_prefix("ai/") {
                    let id = id.to_owned();
                    self.brain_picked(&id, n);
                } else if let Some(key) = id.strip_prefix("writes/") {
                    let all = styles::choices(tongues::code(self.s.text("speech")));
                    if let Some((style, _)) = all.into_iter().nth(n) {
                        let key = key.to_owned();
                        self.update(&key, style);
                    }
                }
            }
        }
    }

    /// The same page anew, with what was just chosen, and at the same place.
    fn again_here(&mut self) {
        self.forget_typed("");
        if let Some(state) = self.settings() {
            state.recorder = Recorder::Rests;
        }
        self.redo();
    }

    fn keep_name(&mut self) {
        let name = self.typed("name").squash();
        let why = called::problem(&name);
        if !why.is_empty() {
            return self.tell_window(&why);
        }
        if let Some(state) = self.settings() {
            state.naming = false;
        }
        self.update("called", name.as_str());
        self.tell_window(&if name.is_empty() {
            "Call me Freefall.".to_owned()
        } else {
            format!("Call me {name} from now on.")
        });
        self.again_here();
    }

    fn keep_tone(&mut self) {
        let text = self.typed("tone").squash();
        let text = text.head(styles::LONGEST as isize);
        if let Some(state) = self.settings() {
            state.wording = !text.is_empty();
        }
        let tone = if text.is_empty() {
            String::new()
        } else {
            format!("{}{text}", styles::MINE)
        };
        self.update("tone", tone);
        self.tell_window(if text.is_empty() {
            "Okay, I talk the normal way."
        } else {
            "Good, I talk to you like that from now on."
        });
        self.again_here();
    }

    // ---- the shortcut for the microphone

    fn record(&mut self, state: Recorder) {
        if let Some(settings) = self.settings() {
            settings.recorder = state;
            self.redo();
        }
    }

    /// Whether the next keys are the new shortcut.
    pub(crate) fn records(&self) -> bool {
        matches!(&self.window, Some(one) if matches!(&one.page, Page::Settings(state) if state.recorder == Recorder::Waits))
    }

    /// Ctrl, Alt and this key are pressed. The two others are taken.
    pub(crate) fn recorded(&mut self, key: u32) {
        if !(65..=90).contains(&key) && key != 32 || key == 'F' as u32 || key == 'X' as u32 {
            return;
        }
        let state = if self.take_key(key) {
            Recorder::Rests
        } else {
            Recorder::Taken
        };
        self.record(state);
    }

    /// The keyboard is somewhere else, or Esc was pressed.
    pub(crate) fn stop_recording(&mut self) {
        if self.records() {
            self.record(Recorder::Rests);
        }
    }

    fn settings_key(&mut self, key: Key) {
        if key == Key::Escape {
            if self.records() {
                return self.stop_recording();
            }
            self.close_window();
        }
    }

    /// There is something new. The page is made anew only then: somebody may be typing a code.
    pub(crate) fn settings_account_changed(&mut self) {
        let state = self.account_state();
        if self
            .settings()
            .is_some_and(|one| one.now == 2 && one.shows != state)
        {
            if let Some(one) = self.settings() {
                one.shows = state;
            }
            self.redo();
        }
        self.brain_account_changed();
    }

    // ---- by voice

    pub(crate) fn settings_intro(&self) -> String {
        let names: Vec<&str> = PAGES.iter().map(|one| one.0).collect();
        format!(
            "My settings. The pages are: {}. Say the name of a page, “read it”, or “close”.",
            names.join(", ")
        )
    }

    pub(crate) fn settings_read(&self, sheet: &Sheet, state: &State) -> String {
        let on = |on: bool| if on { "on" } else { "off" };
        let switches: Vec<String> = sheet
            .placed()
            .iter()
            .filter_map(|one| match &one.item {
                Item::Switch(one) => Some(format!("{}: {}.", one.title, on(one.on))),
                _ => None,
            })
            .collect();
        let rest: Vec<String> = xenode_kit::voice::choices(sheet)
            .into_iter()
            .filter(|one| !matches!(one.kind, "switch" | "page"))
            .map(|one| one.name)
            .collect();
        let rest = if rest.is_empty() {
            String::new()
        } else {
            format!(" Buttons: {}.", rest.join(", "))
        };
        format!("{}. {}{rest}", state.name(), switches.join(" "))
    }

    /// “Next” and “back”.
    pub(crate) fn settings_step(&mut self, back: bool) {
        let Some(now) = self.settings().map(|one| one.now) else {
            return;
        };
        let next = if back {
            now.checked_sub(1)
        } else {
            Some(now + 1).filter(|n| *n < PAGES.len())
        };
        if let Some(n) = next {
            self.settings_turned(n);
        }
    }

    /// The name of a page. Everything else is for whoever answers for every window.
    pub(crate) fn settings_answer(&mut self, key: &str) -> bool {
        if self.brain_said(key) {
            return true;
        }
        let page = PAGES.iter().position(|(name, _)| {
            let name = name.to_lowercase();
            xenode_py::Re::of(
                &format!(r"(?:(?:open|show|go to|the) )*{name}(?: (?:page|settings))?"),
                "",
            )
            .is(key)
        });
        if let Some(n) = page {
            if self.settings().is_some_and(|one| one.now != n) {
                self.settings_turned(n);
            }
            return true;
        }
        false
    }
}

/// What it can do by heart, the newest first.
fn moves() -> Vec<Value> {
    let known = habits::load()
        .into_iter()
        .filter(|one| one["code"].as_str().is_some_and(|code| !code.is_empty()));
    known.take(12).collect()
}
