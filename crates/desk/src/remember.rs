//! What the user wants kept, by voice: “remember that …”, “forget …”, own commands and own words. And being discreet with company.

use crate::{Desk, own, private, setup};
use std::sync::LazyLock;
use xenode_memory::{self as memory, Kind, content};
use xenode_mind::{
    launcher::Apps,
    mind::{SKIP, bare, quick, refused},
    onpage, product, router, spelling, window_actions,
};
use xenode_py::{Kind as _, Re, re, text::Str};

/// What do you know about me?
const KNOW: &[&str] = &[
    "what do you know about me",
    "what do you know",
    "what do you remember",
    "what do you remember about me",
    "what have you remembered",
    "what did i tell you to remember",
    "what did i ask you to remember",
    "read my memory",
    "whats in your memory",
    "what is in your memory",
    "what are my commands",
    "which commands did i make",
    "what commands did i make",
    "which words do you know",
];
/// Somebody else can hear it.
const HERE: &[&str] = &[
    "someone is here",
    "someones here",
    "somebody is here",
    "somebodys here",
    "i have company",
    "i have visitors",
    "im not alone",
    "i am not alone",
    "we are not alone",
    "people are here",
    "someone is with me",
    "somebody is with me",
];
/// Nobody else is there any more.
const ALONE: &[&str] = &[
    "you can talk again",
    "you can speak again",
    "you may talk again",
    "talk again",
    "speak again",
    "im alone",
    "i am alone",
    "im alone again",
    "i am alone again",
    "nobody is here",
    "they are gone",
    "theyre gone",
    "everyone is gone",
    "everybody is gone",
];
/// Without “that” only a whole sentence about the user: “remember my birthday” says nothing.
static KEEP: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:remember|keep in mind|don['’]?t forget|do not forget)[,:]? (?:for me )?(?:that|the fact that)[,:]? (?!(?:is|was|one)\b)(\S+ \S.*)|remember[,:]? ((?:my|i|i['’]m|we|our)\b.* (?:is|are|was|were|am|have|has|had|like|likes|love|live|lives|need|needs|want|prefer|take|use|hate|can|can['’]?t|cannot|don['’]?t|speak)\b.+|i (?:am|have|like|love|live|need|want|prefer|take|use|hate|can|can['’]?t|cannot|don['’]?t|speak)\b.+|i['’]m .+)",
        "i",
    )
});
const WHEN: &str = "when(?:ever)? i say";
const VERB: &str = r"(?:please|then|you should|i mean|i want you to|open|close|go|play|search|show|read|write|send|start|stop|turn|switch|type|press|click|scroll|take|make|create|tell|find|look|check|call|set|put|add|save|minimi[sz]e|maximi[sz]e|mute|pause|research)\b";
/// “When I say good morning, open my mail”: the phrase, and what is to be done.
static COMMAND: LazyLock<Vec<Re>> = LazyLock::new(|| {
    vec![
        Re::new(
            &format!(r#"{WHEN}[,:]? [“\"'‘]?(.+?)[”\"'’]?\s*[,:;.…]+[”\"'’]?\s*(.+)"#),
            "i",
        ),
        Re::new(&format!(r#"{WHEN}[,:]? [“\"](.+?)[”\"] (.+)"#), "i"),
        Re::new(&format!("{WHEN}[,:]? (.+?) ({VERB}.*)"), "i"),
    ]
});
static WORD: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:add|learn|remember) (?:the |a |this )?(?:new )?(?:word|name)[,:]? (.+?)(?: to (?:my|your|the) (?:vocabulary|memory|dictionary|words))?",
        "i",
    )
});
static SPELLED: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(.*?)[\s,.:;]*\b(?:spelled|spelt|spelling|spell it|spells?)\b[\s,.:;]*(.+)",
        "i",
    )
});
static FORGET: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:forget|delete from your memory|remove from your memory) (.+)",
        "i",
    )
});
static ABOUT: LazyLock<Re> =
    LazyLock::new(|| Re::new("what do you (?:know|remember) about (.+)", "i"));
/// Half a sentence, because of a pause in the middle: what to ask, and what goes between the halves.
static HALF: LazyLock<Vec<(Re, &str, &str)>> = LazyLock::new(|| {
    vec![
        (
            Re::new("(?:remember|keep in mind) that", "i"),
            "What shall I remember?",
            " ",
        ),
        (
            Re::new(&format!(r"{WHEN}[,:]? \S+(?: \S+){{0,4}}"), "i"),
            "And what shall I do then?",
            ", ",
        ),
        (Re::new(WHEN, "i"), "What will you say?", " "),
        (
            Re::new("(?:add|learn) (?:the |a )?(?:new )?(?:word|name)", "i"),
            "Which word?",
            " ",
        ),
    ]
});
/// Seconds for the other half.
const WAITS: f64 = 30.0;
const PAGE: usize = 5;
/// What other parts of the app listen for while they are on, besides the lists that they have themselves.
const OTHERS: &[&str] = &[
    "click",
    "mark",
    "drag",
    "faster",
    "slower",
    "spell that",
    "scratch that",
    "correct that",
    "delete that",
    "new line",
    "new paragraph",
    "open settings",
    "settings",
    "close",
    "next",
    "back",
    "wait longer",
    "wait less",
    "keep it",
    "read it",
    "log me in",
    "save a login",
    "make a new password",
    "read in the code",
    "check my sign in",
];
static OPENING: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:(?:double |right |middle )?click|press|type|select|replace|correct|scroll|drag|hold|release|remember|forget|when i say|add the word|mouse grid|speak|(?:show|hide) (?:the )?(?:numbers|grid)|(?:start|stop) (?:dictation|dictating|scrolling|with windows)|(?:restart|close|quit) freefall|set up)\b",
        "",
    )
});
static NUMBER: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:(?:\d+|zero|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|(?:thir|four|fif|six|seven|eigh|nine)teen|(?:twen|thir|for|fif|six|seven|eigh|nine)ty|hundred)\s?)+",
        "",
    )
});
static YOURS: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
    vec![
        (Re::new(r"\bi['’]m\b", "i"), "you're"),
        (Re::new(r"\bi am\b", "i"), "you are"),
        (Re::new(r"\bi was\b", "i"), "you were"),
        (Re::new(r"\bi\b", "i"), "you"),
        (Re::new(r"\bmy\b", "i"), "your"),
        (Re::new(r"\bme\b", "i"), "you"),
        (Re::new(r"\bmine\b", "i"), "yours"),
        (Re::new(r"\bmyself\b", "i"), "yourself"),
    ]
});

/// What the user said about themselves, said back: "my doctor" -> "your doctor".
pub fn yours(text: &str) -> String {
    let told = YOURS
        .iter()
        .fold(text.to_owned(), |text, (mine, your)| mine.sub(your, &text));
    product::theirs(&told)
}

pub fn dot(text: &str) -> String {
    let end = text.last().is_some_and(|one| ".!?".contains(one));
    format!("{text}{}", if end { "" } else { "." })
}

pub fn sentence(text: &str) -> String {
    dot(&format!("{}{}", text.head(1).up(), text.cut(1, isize::MAX)))
}

/// “My doctor” is what “my doctor is Dr. Rao” is about. “My name” is not what “my doctor's name is …” is about.
pub fn meant(what: &str, fact: &str) -> bool {
    let subject = re!(r"\b(?:is|are|was|were|has|have)\b", "i").split_some(fact, 1)[0];
    let wanted = content(what);
    wanted == content(fact) || wanted == content(subject) || bare(what) == bare(fact)
}

/// Whether another part of the app listens for exactly this, now or while a mode is on.
pub fn fixed(key: &str) -> bool {
    [
        own::SLEEP,
        own::WAKE,
        own::REPEAT,
        own::MORE,
        own::HELP,
        own::STATE,
        own::DID,
        own::HEARD,
        KNOW,
        HERE,
        ALONE,
        SKIP,
        OTHERS,
    ]
    .iter()
    .any(|all| all.contains(&key))
        || own::MODES.iter().any(|one| one.0 == key)
}

/// A request of its own, and not the other half of the last one.
pub fn complete(text: &str, apps: &Apps) -> bool {
    fixed(&bare(text))
        || KEEP.starts(text)
        || FORGET.starts(text)
        || COMMAND.iter().any(|way| way.starts(text))
        || quick(text).is_some_and(|steps| !steps.is_empty())
        || by_rules(text, apps)
}

/// Whether the fixed rules carry out this request alone. Text to type is none of these.
pub fn by_rules(text: &str, apps: &Apps) -> bool {
    window_actions::plan(text, Some(apps)).is_some()
        || onpage::clear(text, apps)
        || router::parse(text, apps).is_some_and(|plan| {
            !matches!(&*plan.kind, "clarify" | "app_type") && plan.play.is_empty()
        })
}

/// Another part of the app takes this phrase, so a command with this name would never run.
pub fn taken(phrase: &str, apps: &Apps) -> bool {
    let key = bare(phrase);
    fixed(&key)
        || setup::takes(&key)
        || OPENING.starts(&key)
        || NUMBER.is(&key)
        || private::words::request(phrase).is_some()
        || by_rules(phrase, apps)
}

/// What a phrase asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish<'t> {
    /// Somebody else can hear it, or nobody any more.
    Company(bool),
    /// All that is known. Or only the commands, or only the words.
    All(Option<Kind>),
    /// Only half a sentence: what to ask, and what goes between the halves.
    Half(&'static str, &'static str),
    /// The phrase, and what is to be done then.
    Command(&'t str, &'t str),
    Word(&'t str),
    Fact(&'t str),
    Forget(&'t str),
    About(&'t str),
}

/// What `text` asks for. None: it is for somebody else.
pub fn wish(text: &str) -> Option<Wish<'_>> {
    let (key, plain) = (bare(text), text.strip(" .!?"));
    let has = |all: &[&str]| all.contains(&key.as_str());
    if has(HERE) || has(ALONE) {
        return Some(Wish::Company(has(HERE)));
    }
    if has(KNOW) {
        return Some(Wish::All(if key.contains("commands") {
            Some(Kind::Command)
        } else if key.contains("words") {
            Some(Kind::Word)
        } else {
            None
        }));
    }
    if let Some(found) = COMMAND.iter().find_map(|way| way.full(plain)) {
        return Some(Wish::Command(found.g(1), found.g(2)));
    }
    if let Some((_, asks, between)) = HALF.iter().find(|one| one.0.is(plain)) {
        return Some(Wish::Half(asks, between));
    }
    let other = re!(r" to (?:the|my|a|this)\b", "i");
    if let Some(found) = WORD.full(plain).filter(|found| !other.has(found.g(1))) {
        return Some(Wish::Word(found.g(1)));
    }
    if let Some(found) = KEEP.full(plain) {
        let fact = if found.g(1).is_empty() { 2 } else { 1 };
        return Some(Wish::Fact(found.g(fact)));
    }
    if let Some(found) = FORGET.full(plain) {
        return Some(Wish::Forget(found.g(1)));
    }
    ABOUT.full(plain).map(|found| Wish::About(found.g(1)))
}

fn things(many: usize) -> String {
    format!("{many} thing{}", if many > 1 { "s" } else { "" })
}

#[derive(Default)]
pub struct Remember {
    /// While the rest of a sentence is still to come: when the first half was said, its words, and what goes between the halves.
    half: Option<(f64, String, &'static str)>,
    /// What “read on” goes on with.
    rest: Vec<String>,
    /// One of the user's commands is being carried out.
    running: bool,
}

impl Desk {
    /// The other half of a sentence is still to come: it is for nobody else, even when it is “go to sleep”.
    pub fn remember_on(&self) -> bool {
        let half = self.remember.half.as_ref();
        half.is_some_and(|half| self.now - half.0 < WAITS)
    }

    pub(crate) fn remember_stop(&mut self) {
        self.remember.half = None;
        self.remember.rest.clear();
    }

    /// Whether this phrase was about what is remembered, or one of the user's own commands.
    pub(crate) fn remember_hear(&mut self, text: &str) -> bool {
        let polite = Re::of(
            &format!(
                r"^\W+|^(?:(?:hey|ok|okay|please|freefall|free fall|{}|can you|could you|i want you to)\b[\s,.!]*)+",
                product::pattern()
            ),
            "i",
        );
        let text = polite.sub("", &text.squash());
        if self.remember.running {
            return false;
        }
        let (on, key) = (self.remember_on(), bare(&text));
        if on && own::REPEAT.contains(&key.as_str()) {
            return false;
        }
        if let Some((_, first, between)) = self.remember.half.take().filter(|_| on) {
            if refused(&key) {
                self.say("Okay, I won't.");
                return true;
            }
            let goes_on = first.low().starts_with("when")
                || !complete(&text, &self.world.screen().apps(true));
            if goes_on && self.remembers(&format!("{first}{between}{text}")) {
                return true;
            }
        }
        self.remembers(&text)
    }

    fn remembers(&mut self, text: &str) -> bool {
        let (key, plain) = (bare(text), text.strip(" .!?"));
        let rest = std::mem::take(&mut self.remember.rest);
        if own::MORE.contains(&key.as_str()) && !rest.is_empty() {
            self.tell_some(rest, "");
            return true;
        }
        let own = memory::load().commands.into_iter().find(|one| one.0 == key);
        if let Some((_, request)) = own {
            self.own_command(&request);
            return true;
        }
        match wish(text) {
            Some(Wish::Company(true)) => {
                self.show(
                    "Okay. From now on, longer and personal answers are only on the screen. Say “you can talk again” when you are alone.",
                    300,
                );
                self.quiet(true);
            }
            Some(Wish::Company(false)) if self.s.on("quiet") => {
                self.quiet(false);
                self.show("Okay, I talk again.", 300);
            }
            Some(Wish::All(only)) => self.tell_all(only),
            Some(Wish::Half(asks, between)) => {
                self.remember.half = Some((self.now, plain.to_owned(), between));
                self.show(asks, 300);
            }
            Some(Wish::Command(phrase, request)) => self.new_command(plain, phrase, request),
            Some(Wish::Word(word)) => self.new_word(word),
            Some(Wish::Fact(fact)) => self.new_fact(fact),
            Some(Wish::Forget(what)) => return self.forget(what),
            Some(Wish::About(what)) => return self.tell_about(what),
            _ => return false,
        }
        true
    }

    // ---- facts

    fn new_fact(&mut self, text: &str) {
        let known = memory::load().facts;
        let why = memory::add(Kind::Fact, &[text]);
        if !why.is_empty() {
            return self.say(&why);
        }
        let text = memory::load().facts.pop().unwrap_or_default();
        let mut answer = format!("Okay: {}", dot(&yours(&text)));
        let subject = re!(r"(?:my|our|i) .*?\b(?:is|are|live|work)\b", "i").matches(&text);
        let older = subject.and_then(|subject| {
            let start = subject[0].casefold();
            let same =
                |one: &&String| one.casefold().starts_with(&start) && bare(one) != bare(&text);
            known.iter().rev().find(same)
        });
        if let Some(older) = older {
            answer += &format!(
                " I also know: {} If that is over, say “forget”, and then that sentence.",
                dot(&yours(older))
            );
        }
        if known.is_empty() {
            let far = if self.s.text("cloud_provider") == "local" {
                ""
            } else {
                ", over the internet to your AI"
            };
            answer += &format!(
                " From now on it goes along with your requests{far}, so that I know it in every task."
            );
        }
        self.tell(&answer, 600);
    }

    /// What is known, in sentences.
    fn told_of(found: &[(Kind, String)]) -> Vec<String> {
        let commands = memory::load().commands;
        let told = |(kind, text): &(Kind, String)| match kind {
            Kind::Command => {
                let request = commands.iter().find(|one| one.0 == *text);
                let request = request.map_or("", |one| one.1.as_str());
                format!(
                    "When you say “{}”, I do this: {}",
                    product::theirs(text),
                    dot(&product::theirs(request))
                )
            }
            Kind::Word => format!("I know the word {}.", product::theirs(text)),
            _ => sentence(&yours(text)),
        };
        found.iter().map(told).collect()
    }

    /// `only`: only the commands, or only the words.
    fn tell_all(&mut self, only: Option<Kind>) {
        let found = everything();
        if found.is_empty() {
            return self.say(
                "I know nothing about you yet. Say, for example: remember that my doctor is Dr. Rao.",
            );
        }
        let found: Vec<_> = found
            .into_iter()
            .filter(|one| only.is_none_or(|only| only == one.0))
            .collect();
        if found.is_empty() {
            return self.say(if only == Some(Kind::Command) {
                "You have made none yet. Say, for example: when I say good morning, open my mail."
            } else {
                "You have added none yet. Say, for example: add the word Kaveen."
            });
        }
        let before = format!("I know {}. ", things(found.len()));
        self.tell_some(Desk::told_of(&found), &before);
    }

    /// A few at a time.
    fn tell_some(&mut self, mut items: Vec<String>, before: &str) {
        let rest = items.split_off(items.len().min(PAGE));
        let more = match rest.len() {
            0 => String::new(),
            many => format!(" There are {many} more. Say “read on”."),
        };
        self.remember.rest = rest;
        self.tell(&format!("{before}{}{more}", items.join(" ")), 1200);
    }

    fn tell_about(&mut self, what: &str) -> bool {
        let about = Desk::told_of(&memory::matches(what));
        if !about.is_empty() {
            self.tell(&about.join(" "), 600);
            return true;
        }
        let theirs = re!(
            r"me|my (?!meeting|calendar|mail|inbox|computer|pc|screen|file|document)\w+",
            "i"
        );
        if theirs.is(what.strip(" ?.!")) {
            self.say("I know nothing about that.");
            return true;
        }
        false // a question about the world
    }

    fn forget(&mut self, what: &str) -> bool {
        let key = bare(what);
        let what = re!(
            r"^(?:about|what i (?:said|told you) about|everything (?:you know )?about) ",
            "i"
        )
        .sub("", what);
        let plan = &self.plan;
        let works = plan.busy()
            || !plan.asked.is_empty()
            || !plan.hold.is_empty()
            || self.pending.is_some();
        let named =
            re!(r"(?:that (?:my|i)|the (?:word|name|command|phrase)|everything (?:you|about|i))\b");
        if works && !named.starts(&key) {
            return false; // “forget the milk” while the shopping list is being written
        }
        if re!(r"everything(?: (?:you know|you know about me|about me|i (?:have )?told you|you remember|that you know about me))?|all you know about me|me").is(&bare(&what)) {
            match everything().len() {
                0 => self.say("I know nothing about you."),
                many => self.question(
                    &format!(
                        "I would forget everything you told me: {}. That can't be undone. Shall I?",
                        things(many)
                    ),
                    "forget everything",
                    |desk, sure| desk.forgets("everything", sure),
                ),
            }
            return true;
        }
        let found = memory::matches(&what);
        if found.is_empty() {
            let theirs = re!(r"(?:my|that|what|when i say|the (?:word|name|command|phrase))\b");
            if theirs.starts(&key) {
                self.say("I know nothing about that.");
                return true;
            }
            return false;
        }
        if let [(kind, text)] = &found[..]
            && (*kind != Kind::Fact || meant(&what, text))
        {
            self.forgets(&what, true);
            return true;
        }
        let names: Vec<String> = Desk::told_of(&found[..found.len().min(3)])
            .into_iter()
            .map(|one| {
                if one.size() <= 90 {
                    return one;
                }
                let start = one.head(88);
                format!("{}…", start.rsplit_once(' ').map_or(start, |one| one.0))
            })
            .collect();
        let more = match found.len() {
            many @ 4.. => format!(" And {} more.", many - 3),
            _ => String::new(),
        };
        self.question(
            &format!(
                "I would forget {}. {}{more} Shall I?",
                things(found.len()),
                names.join(" ")
            ),
            "",
            move |desk, sure| desk.forgets(&what, sure),
        );
        true
    }

    fn forgets(&mut self, what: &str, sure: bool) {
        if !sure {
            return self.say("Okay, I keep it.");
        }
        let told = match memory::drop(what) {
            None => memory::LOCKED.to_owned(),
            Some(gone) => match &gone[..] {
                [one] => format!("Forgotten: {}", dot(&yours(one))),
                all => format!("I forgot {} things.", all.len()),
            },
        };
        self.say(&told);
    }

    // ---- own commands

    /// `whole`: all of what was said.
    fn new_command(&mut self, whole: &str, phrase: &str, request: &str) {
        let request = re!(
            r"^(?:then|please|you should|i want you to|do this|that means|it means)\b[,:]? *",
            "i"
        )
        .sub("", request.bare());
        if re!(r"i mean\b", "i").starts(&request) {
            return self.new_fact(whole); // “when I say mum, I mean Asha”: that is no command, but good to know
        }
        let key = bare(phrase);
        if taken(phrase, &self.world.screen().apps(true)) {
            return self.say(&format!(
                "“{}” already means something. Please take other words.",
                product::theirs(phrase)
            ));
        }
        let why = memory::add(Kind::Command, &[phrase, &request]);
        if !why.is_empty() {
            return self.say(&why);
        }
        let told = format!(
            "Okay. When you say “{}”, I do this: {}",
            product::theirs(&key),
            dot(&product::theirs(request.strip(" .!?")))
        );
        self.tell(&told, 400);
    }

    /// Like the user's own words, with every question that belongs to them.
    fn own_command(&mut self, request: &str) {
        self.plan.ignored = 0; // it was meant for the app, whatever was said in the room before
        self.remember.running = true;
        if !self.mine(request) {
            if self.enabled() {
                self.hear(request, true);
            } else {
                self.run(request);
            }
        }
        self.remember.running = false;
    }

    // ---- own words

    fn new_word(&mut self, text: &str) {
        let spelled = SPELLED.full(text);
        let heard = spelled.as_ref().map_or(text, |found| found.g(2));
        let (mut letters, unknown) = spelling::characters(heard);
        if spelled.is_some() {
            if !unknown.is_empty() || !letters.replace(' ', "").is_alpha() {
                return self.say("I did not understand all the letters. Please say: add the word, spelled, and then spell it, for example with november, alpha.");
            }
        } else if !unknown.is_empty() || re!(r"\w+").all(text).len() < 3 {
            letters.clear(); // a word as it was heard
        }
        let word = if letters.is_empty() {
            text.to_owned()
        } else {
            letters.title()
        };
        let why = memory::add(Kind::Word, &[&word]);
        if !why.is_empty() {
            return self.say(&why);
        }
        let word = memory::words().pop().unwrap_or_default();
        let letters: Vec<String> = word
            .replace(' ', "")
            .up()
            .chars()
            .map(String::from)
            .collect();
        self.say(&format!(
            "Okay, I know the word {} now: {}.",
            product::theirs(&word),
            letters.join(", ")
        ));
    }

    // ---- company

    fn quiet(&mut self, on: bool) {
        self.s.put("quiet", on);
        self.save();
    }
}

/// All that can be forgotten.
fn everything() -> Vec<(Kind, String)> {
    let data = memory::load();
    let facts = data.facts.into_iter().chain(data.learned);
    let commands = data.commands.into_iter().map(|one| (Kind::Command, one.0));
    let words = memory::words().into_iter().map(|one| (Kind::Word, one));
    facts
        .map(|one| (Kind::Fact, one))
        .chain(commands)
        .chain(words)
        .collect()
}
