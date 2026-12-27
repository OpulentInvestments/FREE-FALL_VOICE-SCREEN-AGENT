//! Turns what the user says into steps, and updates the plan when they say more.
//!
//! Known commands need no model at all (`quick`). For the rest the model gets words only: the request, the plan so far,
//! app names and the site in front. No picture, no window title, no page content. It answers in short lines, one step
//! each: few tokens, so a plan takes about a second.

use std::{collections::HashSet, sync::LazyLock};

use serde::{Deserialize, Serialize};
use xenode_py::{Kind, Re, Str, difflib, re, re::escape};

use crate::{
    intent::{sensitive, strong},
    launcher::{self as L, Apps},
    tongues, window_actions as WA,
};

/// What the model is told. The text is measured: it is taken from Python by script and never edited here.
pub const GUIDE: &str = include_str!("../guides/mind-guide.txt");

pub const TALK: &[&str] = &["say", "ask"];

pub const FLOW: &[&str] = &["drop", "first", "wait", "none"];

pub const FREE: &[&str] = &[
    "app", "site", "search", "play", "wiki", "web", "read", "note", "write", "add", "click",
    "type", "do", "say", "ask",
];

pub const KINDS: &[&str] = &[
    "add", "app", "ask", "click", "do", "drop", "first", "media", "none", "note", "play", "press",
    "read", "say", "scroll", "search", "site", "tab", "type", "volume", "wait", "web", "wiki",
    "window", "write",
];

/// Steps that only a listener inside Freefall asks for. They are in no list above, so a model cannot write them.
pub const LOCAL: &[(&str, &str)] = &[
    ("point", "pointer"),
    ("drag", "pointer"),
    ("roll", "pointer"),
    ("dictate", "dictate"),
    ("edit", "dictate"),
    ("login", "vault"),
    ("secret", "vault"),
];

pub const CHOICES: &[(&str, &[&str])] = &[
    ("scroll", &["up", "down", "top", "bottom"]),
    ("media", &["pause", "play", "next", "previous", "what"]),
    ("volume", &["up", "down", "mute", "unmute"]),
];

/// Opening something is harmless and easy to leave again, so it may start while the user is still talking.
/// "run" is a complete command of the user's own that the fixed rules carry out alone.
pub const EARLY: &[&str] = &["app", "site", "search", "wiki", "web", "run"];

pub const MODIFIERS: &[&str] = &["win", "ctrl", "alt", "shift"];

pub const MARKS: &[&str] = &[
    "plus",
    "minus",
    "comma",
    "period",
    "slash",
    "backslash",
    "semicolon",
    "quote",
    "backtick",
    "bracketleft",
    "bracketright",
];

pub const KEYS: &[&str] = &[
    "backspace",
    "delete",
    "down",
    "end",
    "enter",
    "escape",
    "f1",
    "f10",
    "f11",
    "f12",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
    "f7",
    "f8",
    "f9",
    "home",
    "insert",
    "left",
    "menu",
    "numpad0",
    "numpad1",
    "numpad2",
    "numpad3",
    "numpad4",
    "numpad5",
    "numpad6",
    "numpad7",
    "numpad8",
    "numpad9",
    "numpadenter",
    "numpadminus",
    "numpadmultiply",
    "numpadperiod",
    "numpadplus",
    "numpadslash",
    "pagedown",
    "pageup",
    "right",
    "space",
    "tab",
    "up",
];

/// Only the user's own words may press these: something could be lost. Nobody may press the last ones: they open a
/// command line, lock the PC, where no voice is heard, or belong to Freefall itself.
pub static CAREFUL: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:ctrl\+(?:shift\+)?(?:w|q|f4)|alt\+f4|(?:ctrl\+)?shift\+delete|win\+(?!(?:shift\+)?(?:up|down|left|right)$|(?:tab|d|e|i|a|n|m|s|v|period|plus|minus|home|shift\+s)$).*)",
        "",
    )
});

pub static NEVER: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"win\+(?:.*\+)?[rxl]|.*ctrl\+alt\+(?:delete|[xfj]).*|win\+ctrl\+.*",
        "",
    )
});

pub const KEY_NAMES: &[(&str, &str)] = &[
    ("return", "enter"),
    ("esc", "escape"),
    ("control", "ctrl"),
    ("del", "delete"),
    ("spacebar", "space"),
    ("space bar", "space"),
    ("windows", "win"),
    ("option", "alt"),
    ("+", "plus"),
    ("=", "plus"),
    ("-", "minus"),
    (",", "comma"),
    (".", "period"),
    ("dot", "period"),
    ("/", "slash"),
    ("page up", "pageup"),
    ("page down", "pagedown"),
    ("back space", "backspace"),
    ("context menu", "menu"),
    ("insert", "insert"),
];

pub const NUMBERS: &[(&str, i64)] = &[
    ("zero", 0),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
];

pub static MESSENGER: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:web\.|www\.)?(whatsapp|telegram|signal|messenger|slack|discord|(?:microsoft )?teams|instagram|skype)\b",
        "i",
    )
});

/// Only a last sentence of its own, never words inside the text of a message.
pub static UNSENT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r#"(?:(?<=[.!”\"])\s*|\s*[,;]\s*(?:and |but )?|\s+(?:and|but) )(?:do not|don['’]t) send(?: it| the message)?(?: yet)?[.!]?$|,?\s+without sending(?: it)?[.!]?$"#,
        "i",
    )
});

pub static WORK: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:add|type|write|note|calculate|compute|work out|multiply|divide|subtract|search|look up|send|play|create|make|put|delete|remove|rename|copy|find|set|turn|save|book|reply|fill|count)\b",
        "i",
    )
});

pub static AGAINST: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:no|not|don['’]?t|do not|never|stop|cancel|forget|leave|instead|wait|before|after|later|i will|i['’]ll|i want|i would|i['’]d|so that|i can)\b",
        "i",
    )
});

pub static LIMITS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:except|without|only|just|nothing|none|the ones?|everything|all but|but|unless|if|over|under|than|until|keep|stays?|those|these|it|them|there|we|us|our|my|mine|me|i|you|your|he|she|his|her|should|must|have to|has to|needs?|please|nicht|ohne|nur|außer|sauf|sans|sin|solo)\b",
        "i",
    )
});

pub static BLIND: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:sorry,? )?i (?:can['’]?t|cannot|can not|don['’]?t|do not|am unable to|am not able to) (?:\w+ )?(?:tell|see|find|know|read|check|view)\b[^.]*\b(?:window|screen|page|app|site|open)\b",
        "i",
    )
});

pub const SITE_WORDS: &[(&str, &str)] = &[
    ("google", "Google"),
    ("youtube", "YouTube"),
    ("youtube music", "YouTube Music"),
    ("wikipedia", "Wikipedia"),
    ("bing", "Bing"),
];

pub const STOP: &[&str] = &[
    "stop",
    "stop now",
    "stop it",
    "stop that",
    "stop this",
    "stop everything",
    "stop the task",
    "cancel",
    "cancel that",
    "cancel it",
    "cancel this",
    "cancel everything",
    "cancel task",
    "cancel the task",
    "never mind",
    "nevermind",
    "forget it",
    "forget that",
    "abort",
    "emergency stop",
    "stop right now",
    "stop immediately",
    "stop working",
    "halt",
    "freeze",
    "stop stop",
    "no stop",
    "stop freefall",
    "free fall stop",
];

pub const HOLD: &[&str] = &[
    "wait",
    "wait wait",
    "pause",
    "hold on",
    "hang on",
    "one second",
    "one moment",
    "one minute",
    "just a second",
    "just a moment",
    "wait a second",
    "wait a minute",
    "wait a moment",
    "hold it",
    "pause it",
    "pause the task",
];

pub const GO: &[&str] = &[
    "continue",
    "go on",
    "go ahead",
    "carry on",
    "keep going",
    "resume",
    "proceed",
    "continue please",
    "you can continue",
    "okay continue",
    "ok continue",
];

pub const SKIP: &[&str] = &[
    "skip",
    "skip it",
    "skip that",
    "skip this",
    "skip this step",
    "skip that step",
    "next step",
];

pub const AGAIN: &[&str] = &[
    "try again",
    "try it again",
    "retry",
    "do it again",
    "once again",
    "again",
    "do that again",
    "repeat that",
];

pub const QUIET: &[&str] = &[
    "quiet",
    "be quiet",
    "stop talking",
    "shut up",
    "silence",
    "stop speaking",
];

pub const YES: &[&str] = &[
    "yes",
    "yeah",
    "yep",
    "yes please",
    "yes send it",
    "yes do it",
    "send it",
    "do it",
    "go ahead",
    "approve",
    "approve this action",
    "confirm",
    "allow",
    "allow it",
    "yes go ahead",
    "sure",
    "yes confirm",
    "okay send it",
    "ok send it",
    "okay",
    "ok",
];

pub const NO: &[&str] = &[
    "no",
    "nope",
    "no no",
    "dont",
    "do not",
    "dont send it",
    "do not send it",
    "deny",
    "no dont",
    "no thanks",
    "dont do it",
];

/// Answers to “Shall I?”. A yes with anything else behind it is a change, not a yes.
pub const SURE: &str = "(?:yes|yeah|yep|yup|sure|correct|right|thats right|that is right|thats correct|that is correct|exactly|approved?|confirm(?:ed)?|absolutely|definitely|of course|go ahead|do it|do that|send (?:it|that|them)|(?:delete|post|publish|pay|buy|install|uninstall|export|allow|restart|shut down|sign out)(?: (?:it|that|them|now))?|i (?:allow|permit|approve|agree|accept)(?: (?:this|that|it|you|to this|to that|to it))?|i ?a?m (?:allowing|permitting|approving|okay with|ok with|fine with)(?: (?:this|that|it|you))?|allow (?:this|that)|allowed|(?:i give )?(?:you )?(?:have )?(?:my )?permission(?: granted)?|you (?:may|are allowed(?: to)?)|(?:thats|it is|its) (?:fine|okay|ok|alright|all right)|alright|all right|go for it|(?:yes|yeah|okay|ok) (?:keep both|(?:replace|save|close|move|rename) (?:it|that|them))|looks (?:good|right|fine|correct|okay)|sounds good|okay|ok)";

pub static AGREED: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            "(?:{SURE}|it is|you can|please|thanks|thank you)(?: (?:{SURE}|it is|you can|please|thanks|thank you|and))*"
        ),
        "",
    )
});

pub static REFUSED: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:i (?=dont|do not|never))?(?:no|nope|nah|not|dont|do not|never|wrong|incorrect|thats wrong|that is wrong|thats not|that is not|cancel)\b",
        "",
    )
});

pub const NODS: &[&str] = &[
    "uh",
    "huh",
    "uhhuh",
    "uhuh",
    "aha",
    "right",
    "write",
    "great",
    "good",
    "nice",
    "cool",
    "perfect",
    "awesome",
    "alright",
    "all",
    "okay",
    "ok",
    "yeah",
    "yep",
    "yes",
    "sure",
    "fine",
    "wow",
    "oh",
    "ah",
    "super",
    "excellent",
    "wonderful",
    "lovely",
    "very",
    "got",
    "it",
    "i",
    "see",
];

/// “Okay fine stop”, “no no stop it”, “enough”: whatever stands around it, everything is to stop. Not “stop there”, which is about scrolling
pub static ENDS_IT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:(?:ok|okay|fine|no|nah|hey|oh|please|just|now|alright|all right|enough|yes|yeah|wait|stop|thats|that is|it|this|leave)\s+)*(?:stop|enough|ஸ்டாப்|stap|shtop)(?:\s+(?:it|that|this|now|please|okay|ok|enough|stop|all|everything|thanks|thank you|man|bro|da|pa|yaar))*",
        "",
    )
});

pub static POLITE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^(?:(?:please|i said|i say|i mean|i meant|no|can you|could you|would you|will you|just|now|so|well|okay|ok|hey|hi|freefall|free fall|and|then|also|i want you to|i need you to|go ahead and)[\s,.!]+)+",
        "i",
    )
});

pub static TAIL: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"[\s,]+(?:please|for me|now|right now|thanks|thank you)[.!? ]*$",
        "i",
    )
});

pub static QUICK: LazyLock<Vec<(Re, &str, &str)>> = LazyLock::new(|| {
    vec![
        (Re::new("undo(?: that| it| this)?", "i"), "press", "ctrl+z"),
        (Re::new("redo(?: that| it)?", "i"), "press", "ctrl+y"),
        (
            Re::new(
                "(?:open |show |bring up )?(?:the )?start menu|(?:press |hit )?(?:the )?windows (?:key|button)",
                "i",
            ),
            "press",
            "win",
        ),
        (Re::new("copy(?: that| it| this)?", "i"), "press", "ctrl+c"),
        (Re::new("cut(?: that| it| this)?", "i"), "press", "ctrl+x"),
        (
            Re::new("paste(?: that| it| this)?(?: here)?", "i"),
            "press",
            "ctrl+v",
        ),
        (
            Re::new("select (?:all|everything)(?: the text)?", "i"),
            "press",
            "ctrl+a",
        ),
        (
            Re::new("save(?: it| this| that| the (?:file|note|document))?", "i"),
            "press",
            "ctrl+s",
        ),
        (
            Re::new(
                "(?:refresh|reload)(?: (?:the |this )?(?:page|tab|website|site))?",
                "i",
            ),
            "press",
            "f5",
        ),
        (
            Re::new("zoom in(?: a (?:bit|little))?", "i"),
            "press",
            "ctrl+plus",
        ),
        (
            Re::new("zoom out(?: a (?:bit|little))?", "i"),
            "press",
            "ctrl+minus",
        ),
        (
            Re::new("(?:reset (?:the )?zoom|normal zoom)", "i"),
            "press",
            "ctrl+0",
        ),
        (
            Re::new(
                "(?:turn |put )?(?:the )?(?:volume|sound) up(?: a (?:bit|little))?|(?:turn it up|louder|increase (?:the )?(?:volume|sound))",
                "i",
            ),
            "volume",
            "up",
        ),
        (
            Re::new(
                "(?:turn |put )?(?:the )?(?:volume|sound) down(?: a (?:bit|little))?|(?:turn it down|quieter|(?:decrease|lower|reduce) (?:the )?(?:volume|sound))",
                "i",
            ),
            "volume",
            "down",
        ),
        (
            Re::new(
                "mute(?: (?:it|the (?:sound|volume|computer|pc)|sound))?",
                "i",
            ),
            "volume",
            "mute",
        ),
        (
            Re::new(
                "unmute(?: (?:it|the (?:sound|volume|computer|pc)|sound))?",
                "i",
            ),
            "volume",
            "unmute",
        ),
        (
            Re::new(
                "(?:pause|stop|turn off|pass|paas|pose|paws|post)(?: (?:the|this|that|my))? (?:music|song|video|playback|audio|track)(?: (?:on|in|of) (?:the )?youtube(?: music)?)?|(?:pause|pass|paas|pose|paws|post) (?:the )?youtube(?: music)?",
                "i",
            ),
            "media",
            "pause",
        ),
        (
            Re::new(
                "(?:resume|unpause|play|(?:continue|go on|carry on)(?: (?:with|playing))?|start)(?: (?:the|this))? (?:music|song|video|playback|audio)(?: again)?|play|(?:keep|continue|resume) playing",
                "i",
            ),
            "media",
            "play",
        ),
        (
            Re::new(
                "(?:play |go to |skip to )?(?:the )?next (?:song|track|video)|skip (?:this |the )?(?:song|track)",
                "i",
            ),
            "media",
            "next",
        ),
        (
            Re::new(
                "(?:play |go to |go back to )?(?:the )?(?:previous|last) (?:song|track)",
                "i",
            ),
            "media",
            "previous",
        ),
        (
            Re::new(
                "what(?:s|'s|’s| is)(?: currently| now)? playing(?: here)?(?: right)?(?: now)?|(?:what|which) (?:song|track|music|tune|video) is (?:this|that|it|playing)(?: playing)?(?: right)?(?: now)?|(?:what(?:s|'s|’s| is) (?:the (?:name|title) of )?|who (?:sings|is singing|made) )this(?: (?:song|track|music|tune|video)(?: called)?)|who(?:s|'s|’s| is) singing(?: this)?|what am i (?:listening to|hearing)",
                "i",
            ),
            "media",
            "what",
        ),
    ]
});

pub static ITSELF: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:(?:the|this|that|current|my|active) )*(?:it|this|that|the|my|current|active|window|app|page|screen|browser|one|tab|stuff|thing)?",
        "i",
    )
});

pub static RESUMES: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"\b(?:resume|unpause|continue|go on|carry on|keep)\b", "i"));

pub const AT_ONCE: &[&str] = &[
    "scroll",
    "minimize_all",
    "new_tab",
    "close_others",
    "next_tab",
    "prev_tab",
    "reopen_tab",
    "back",
    "forward",
    "close_tab",
    "minimize",
    "maximize",
    "restore",
    "close",
];

/// How “scroll” is heard, before a word that says where to
pub static ROLLS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:roll|role|rule|crawl|stroll|scrol|troll|squall|scroll)(?:ing)?(?=\s+(?:(?:the|this|a|it|page|screen|little|bit|more|all|way|right|to)\s+)*(?:up|down|top|bottom)\b)",
        "i",
    )
});

/// How “open new tab” is heard: Open UTAB, Open your tap, Open your tablet, Open Newton, OpenAI Utah
pub static NEW_TAB: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:(?:please|can you|could you|now|and|okay|ok|yeah|yes|just)\W+)*open(?:ing|s|ai| ai)?\s+(?:an?\s+|the\s+)?(?:(?:new|your|you|u|knew|another)[\s-]*)?(?:tabs?|taps?|utabs?|utaps?|utah|newton|newtab|tablet)\W*",
        "i",
    )
});

pub static OPENS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:open|opens|launch|start|go to|switch to|bring up)(?: up)? +(.+)",
        "is",
    )
});

pub static GOES_ON: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"(.+?)(?:\s*[,;.]?\s+(?:and|then)\b|[,;]\s+\w).*", "is"));

pub static AFTER: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\W*(.+?)(?:\s*[,;.]?\s+(?:and then|and|then)\b|[,;])[\s,]*(.*)",
        "is",
    )
});

/// “type what I am saying”: from now on every word is written down. What comes behind it is the first of them.
pub static FOLLOW: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\W*(?:(?:please|can you|could you|and|then|now|just|start|begin)\W+)*(?:typ(?:e|ing)|writ(?:e|ing)|tak(?:e|ing)|not(?:e|ing)|put(?:ting)?)(?: (?:out|down|in|exactly|there|here))*(?: (?:what|whatever|what ever|everything|every word|all|the words|as|while|when))(?: that)? (?:i|we)(?:['’]?(?:m|re|ll)| am| are| will| have to)? ?(?:say|saying|speak|speaking|talk|talking|dictate|dictating|tell|telling)(?: (?:to )?you)?(?:,? (?:now|here|there|in there|into it|in it|please|live|on the fly|next|down))*(?:$|[\s.,:;!]+(.*))",
        "is",
    )
});

/// How far a step has come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Todo,
    Active,
    Waiting,
    Done,
    Unsure,
    Failed,
    Skipped,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub kind: String,
    pub arg: String,
    pub state: State,
    /// The user's own words this step came from.
    pub said: String,
    /// And it is all that they asked for.
    pub whole: bool,
    /// What happened, for the user.
    pub note: String,
}

impl Step {
    pub fn new(kind: &str, arg: impl Into<String>) -> Step {
        Step {
            kind: kind.into(),
            arg: arg.into(),
            ..Step::default()
        }
    }

    pub fn said(kind: &str, arg: impl Into<String>, said: &str) -> Step {
        Step {
            said: said.into(),
            ..Step::new(kind, arg)
        }
    }

    pub fn label(&self) -> String {
        describe(self)
    }
}

/// What the model's lines come to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    pub steps: Vec<Step>,
    pub drop: bool,
    pub first: bool,
    pub wait: bool,
    pub ignore: bool,
}

fn has(words: &[&str], word: &str) -> bool {
    words.contains(&word)
}

fn number(word: &str) -> Option<i64> {
    NUMBERS
        .iter()
        .find(|(one, _)| *one == word)
        .map(|(_, n)| *n)
}

fn choices(kind: &str) -> Option<&'static [&'static str]> {
    CHOICES
        .iter()
        .find(|(one, _)| *one == kind)
        .map(|(_, words)| *words)
}

pub fn is_local(kind: &str) -> bool {
    LOCAL.iter().any(|(one, _)| *one == kind)
}

/// A shortcut in one spelling, such as "ctrl+s" or "down x5", or None when it is none that may be pressed.
///
/// `own`: the user said it, so it may also be one with which something could be lost.
pub fn keys(text: &str, own: bool) -> Option<String> {
    let mut text = text.low().strip(" .!?").squash();
    let mut times = 1;
    if let Some(m) = re!(r"(.+?)[ ,]+(?:(\w+) times|(once|twice)|x ?(\d+))").full(&text) {
        let count = [&m[2], &m[4]]
            .into_iter()
            .find(|count| !count.is_empty())
            .unwrap_or(if &m[3] == "once" { "1" } else { "2" });
        times = if count.is_digit() {
            xenode_py::url::int(count).unwrap_or(i64::MAX)
        } else {
            number(count).unwrap_or(0)
        };
        text = m[1].to_owned();
    }
    let text = re!(r"\b(?:the|key|keys|button|please|arrow|and)\b").sub(" ", &text);
    let text = re!(r"\+\s*\+$").sub("+plus", &text);
    let mut text =
        re!(r"\b(?:num(?:eric)?(?: ?pad)?|key ?pad|kp)[ _-]*(?=[\w+*/.-])").sub("numpad ", &text);
    static NAMED: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
        KEY_NAMES
            .iter()
            .filter(|(name, _)| name.size() > 1)
            .map(|(name, plain)| (Re::new(&format!(r"\b{name}\b"), ""), *plain))
            .collect()
    });
    for (name, plain) in &*NAMED {
        text = name.sub(plain, &text);
    }
    let plain = |part: &str| match KEY_NAMES.iter().find(|(name, _)| *name == part) {
        Some((_, plain)) => (*plain).to_owned(),
        None => number(part).map_or(part.to_owned(), |n| n.to_string()),
    };
    let mut parts: Vec<String> = re!(r"\s*(?:\+|\bplus\b(?=\s+\w)|\s)\s*")
        .split(text.bare())
        .into_iter()
        .filter(|p| !p.is_empty())
        .map(plain)
        .collect();
    if let [.., f, n] = &parts[..]
        && f == "f"
        && n.is_digit()
    {
        let key = format!("f{n}");
        parts.truncate(parts.len() - 2);
        parts.push(key);
    }
    if let [.., pad, key] = &parts[..]
        && pad == "numpad"
    {
        let key = match key.as_str() {
            "add" => "plus",
            "subtract" => "minus",
            "decimal" => "period",
            "divide" => "slash",
            "*" | "asterisk" | "star" | "times" => "multiply",
            key => key,
        };
        let key = format!("numpad{key}");
        parts.truncate(parts.len() - 2);
        parts.push(key);
    }
    let key = parts.pop().unwrap_or_default();
    let mut combo: Vec<&str> = MODIFIERS
        .iter()
        .copied()
        .filter(|m| parts.iter().any(|p| p == m))
        .collect();
    combo.push(&key);
    let combo = combo.join("+");
    let known = has(KEYS, &key) || has(MARKS, &key) || re!("[a-z0-9]").is(&key);
    if !known || parts.iter().any(|p| !has(MODIFIERS, p)) || !(1..=50).contains(&times) {
        return None;
    }
    if NEVER.is(&combo) || !own && CAREFUL.is(&combo) {
        return None;
    }
    Some(if times > 1 {
        format!("{combo} x{times}")
    } else {
        combo
    })
}

/// The model's lines as checked steps. Anything outside the list is dropped, never guessed at.
pub fn parse(reply: &str, said: &str) -> Reply {
    let mut out = Reply::default();
    let text = re!(r"(?m)^\s*```.*$").sub("", reply);
    static SLASH: LazyLock<Re> =
        LazyLock::new(|| Re::new(&format!(r" / (?=(?:{})\b)", KINDS.join("|")), ""));
    let text = SLASH.sub("\n", &text);
    for line in text.bare().splitlines().into_iter().take(200) {
        let line = line.bare().strip("`").rbare();
        let plain = re!(r"^\d+[.)]\s+").sub("", line);
        let (kind, _, arg) = plain.partition(" ");
        let (kind, arg) = (kind.rstrip(":="), arg.bare());
        if let Some(step) = out.steps.last_mut().filter(|step| {
            ["note", "add", "type"].contains(&step.kind.as_str()) && !has(KINDS, kind)
        }) {
            // The text goes on over several lines. Steps are always lower case, "Read the label" is not one.
            let more = if step.kind == "add" {
                re!("^Add ").sub("", line)
            } else {
                line.into()
            };
            step.arg = format!("{}\n{more}", step.arg).head(6000).into();
            continue;
        }
        let kind = kind.low();
        let kind = kind.as_str();
        let arg = re!(r"^(?:[=:]\s+|(?:QUESTION|TOPIC|TASK|TEXT|NAME|WORDS|ACTION|KEYS):?\s+)+")
            .sub("", arg);
        let small = arg.low();
        let first = small.split(' ').next().unwrap_or("");
        match kind {
            "drop" => out.drop = true,
            "first" => out.first = true,
            "wait" => out.wait = true,
            "none" => out.ignore = true,
            "press" if keys(&arg, false).is_some() => out
                .steps
                .extend(keys(&arg, false).map(|combo| Step::new("press", combo))),
            "volume" if choices("volume").is_some_and(|all| has(all, &small)) => {
                out.steps.push(Step::new("volume", small))
            }
            "volume" if re!(r"\d{1,3}%?").is(&arg) => {
                let level = xenode_py::re::number(arg.rstrip("%")).unwrap_or(0).min(100);
                out.steps.push(Step::new("volume", level.to_string()));
            }
            "tab" if small == "reload" => out.steps.push(Step::new("press", "f5")),
            _ if choices(kind).is_some_and(|all| has(all, first)) => {
                out.steps.push(Step::new(kind, first))
            }
            "window" | "tab" if !arg.is_empty() => out.steps.push(Step::new(kind, arg)),
            _ if has(FREE, kind) && !arg.is_empty() => {
                let mut arg = arg.as_str();
                if arg.len() > 1
                    && arg.starts_with('"')
                    && arg.ends_with('"')
                    && !["do", "say"].contains(&kind)
                {
                    arg = &arg[1..arg.len() - 1];
                }
                let written = if ["note", "add", "type"].contains(&kind) {
                    arg.replace("\\n", "\n")
                        .replace("\\t", "  ")
                        .replace("\\\"", "\"")
                        .strip("\n")
                        .to_owned()
                } else {
                    arg.to_owned()
                };
                out.steps.push(Step::new(kind, written.head(6000)));
            }
            _ if out.steps.is_empty() && line.size() > 12 && !has(KINDS, kind) => {
                out.steps.push(Step::new("say", line.head(400))); // a plain sentence instead of a step
                break;
            }
            _ => {}
        }
    }
    for step in &mut out.steps {
        step.arg = step.arg.strip("\n ").into();
    }
    if !out.steps.is_empty() {
        out.ignore = false;
    }
    out.steps = guard(out.steps, said);
    for step in &mut out.steps {
        step.said = said.into();
    }
    out
}

/// Without a messenger that nobody spoke of. “Open the chat with Mina” is about a chat that is open somewhere, and the
/// model once went to WhatsApp for it. `known`: all that the model was told, so also what the person asked to remember
/// and what is open.
pub fn unasked(steps: Vec<Step>, known: &str) -> Vec<Step> {
    let known = re!("['’]").sub("", &known.casefold());
    let words = re!(r"\w+").all(&known);
    let spoken: HashSet<String> = (1..=3)
        .flat_map(|n| (0..words.len()).map(move |at| (at, n)))
        .map(|(at, n)| words[at..(at + n).min(words.len())].concat())
        .collect();
    if ["meeting", "call", "join", "besprechung", "anruf"]
        .iter()
        .any(|word| spoken.contains(*word))
    {
        return steps;
    }
    let named = |name: &str| {
        spoken.iter().any(|word| {
            word.size() > 3 && name.starts_with(word.as_str())
                || word.size().abs_diff(name.size()) < 3 && difflib::ratio(word, name) >= 0.7
        })
    };
    let next: Vec<bool> = steps
        .iter()
        .skip(1)
        .map(|s| ["click", "do"].contains(&s.kind.as_str()))
        .chain([false])
        .collect();
    let unasked = |s: &Step, next: bool| {
        next && ["site", "app"].contains(&s.kind.as_str())
            && MESSENGER
                .matches(s.arg.bare())
                .is_some_and(|m| !named(m[1].casefold().words().last().copied().unwrap_or("")))
    };
    steps
        .into_iter()
        .zip(next)
        .filter(|(s, next)| !unasked(s, *next))
        .map(|(s, _)| s)
        .collect()
}

/// “Write that I am late” in a chat means that it goes out. The model added “Do not send it”, and nobody had said so.
pub fn sending(mut steps: Vec<Step>, said: &str) -> Vec<Step> {
    let limits = re!(
        r"\b(?:not|draft|without|before|after|later|yet|only|just|never|stop|unsent|hold|leave|wait|until|first|check|myself|nicht|kein\w*|erst|pas|sans)\b|n['’]?t\b",
        "i"
    );
    if !limits.has(said) {
        for s in steps.iter_mut().filter(|s| s.kind == "do") {
            let arg = UNSENT.sub("", &s.arg);
            if !arg.bare().is_empty() {
                s.arg = arg.bare().into();
            }
        }
    }
    steps
}

/// “Add up 120 and 45 in the calculator” is more than opening the calculator. The model once left the sum out, and the
/// work looked done.
pub fn rest(mut reply: Reply, said: &str) -> Reply {
    // “Open the calculator. Add up …”: only what is said in one sentence belongs together for sure. The other may come from a radio.
    let sentences = re!(r"(?<=[.!?])\s+(?=[A-Z])").split(said.bare());
    let Some(one) = sentences.into_iter().find(|s| WORK.has(s)) else {
        return reply;
    };
    let steps = &reply.steps;
    let opens = |s: &Step| s.kind == "app" || s.kind == "site" && re!(r"[\w .-]+").is(&s.arg);
    let there = |s: &Step| {
        s.arg
            .words()
            .last()
            .is_some_and(|last| Re::of(&format!(r"\b{}\b", escape(last)), "i").has(one))
    };
    if !steps.is_empty()
        && !reply.wait
        && !reply.drop
        && !one.is_empty()
        && !AGAINST.has(said)
        && steps.iter().all(opens)
        && steps.iter().any(there)
        && re!(r"\w+")
            .iter(WORK.split_some(one, 1).last().copied().unwrap_or(""))
            .count()
            > 2
    {
        reply.steps.push(Step::said("do", one.rbare(), said));
    }
    reply
}

/// The model once asked “Which travel mug? I can't tell from the window”, with the mug in front. It sees nothing itself,
/// but a task does.
pub fn look(mut reply: Reply, said: &str) -> Reply {
    if let [step] = &reply.steps[..]
        && ["say", "ask"].contains(&step.kind.as_str())
        && !reply.wait
        && !reply.drop
        && BLIND.starts(&step.arg.replace('’', "'"))
        && said.words().len() > 3
    {
        reply.steps = vec![Step::said("do", said.bare(), said)];
    }
    reply
}

/// What the user said, without the sentences that the plan left out and that ask for nothing: a radio told the weather,
/// and it went on the list.
pub fn own(said: &str, task: &str) -> String {
    if sensitive(task) || re!(r"(?:clear|empty|move|clean|wipe|reset)\b", "i").starts(task) {
        return said.into(); // what limits it must not get lost
    }
    let task = task.casefold();
    let there = re!(r"\w{3,}").all(&task);
    let kept: Vec<&str> = re!(r"(?<=[.!?])\s+")
        .split(said.bare())
        .into_iter()
        .filter(|s| {
            let small = s.casefold();
            let mut words = re!(r"\w{3,}").all(&small).into_iter();
            re!(r"\w+").iter(s).count() < 4
                || WORK.has(s)
                || AGAINST.has(s)
                || LIMITS.has(s)
                || words.any(|w| {
                    !["the", "and", "for", "with", "this", "that"].contains(&w)
                        && there.contains(&w)
                })
        })
        .collect();
    if kept.is_empty() {
        said.into()
    } else {
        kept.join(" ")
    }
}

/// Sending, paying and deleting go through the one path that asks first, whatever the model wrote.
pub fn guard(mut steps: Vec<Step>, said: &str) -> Vec<Step> {
    let asked_enter = re!(r"\b(?:enter|return|new ?line|next line)\b", "i").has(said);
    if steps.iter().any(|s| s.kind == "do" && sensitive(&s.arg)) {
        steps.retain(|s| s.kind != "type"); // the do step writes the message itself
    }
    let asked_press = re!(r"\bpress\b", "i").has(said);
    let risky = steps.iter().any(|s| match s.kind.as_str() {
        "press" => {
            ["enter", "ctrl+enter", "alt+s"].contains(&s.arg.as_str()) && !asked_enter
                || ["delete", "ctrl+d"].contains(&s.arg.as_str()) && !asked_press
        }
        "click" => strong(&s.arg),
        _ => false,
    });
    if !risky {
        return steps;
    }
    let whole = match said.bare() {
        "" => steps
            .iter()
            .find(|s| s.kind == "do")
            .map_or(String::new(), |s| s.arg.clone()),
        said => said.into(),
    };
    let mut kept: Vec<Step> = steps
        .into_iter()
        .take_while(|s| !["press", "click", "type", "do"].contains(&s.kind.as_str()))
        .collect();
    kept.push(Step::new("do", whole));
    kept
}

fn big(word: &str) -> String {
    word.title()
}

/// The step as an ordinary typed request, for routes that already exist. None when it needs its own.
pub fn command(step: &Step) -> Option<String> {
    let arg = step.arg.bare();
    Some(match step.kind.as_str() {
        "app" | "site" => format!("Open {arg}"),
        "search" => {
            let (place, colon, words) = arg.partition(":");
            let place = place.bare().low();
            if colon.is_empty() {
                return Some(format!("Search google for {arg}"));
            }
            if SITE_WORDS.iter().any(|(site, _)| *site == place) {
                format!("Search {place} for {}", words.bare())
            } else {
                format!(
                    "Search google for {}",
                    format!("{} {place}", words.bare()).bare()
                )
            }
        }
        "play" => format!("Play {arg}"),
        "click" => format!("Click {arg}"),
        "scroll" => match arg {
            "top" => "Scroll to the top".into(),
            "bottom" => "Scroll to the bottom".into(),
            way => format!("Scroll {way}"),
        },
        "window" => {
            let plain = re!("^(?:snap |show |the |this )+", "i").sub("", arg);
            let (verb, _, rest) = plain.partition(" ");
            match plain.low().as_str() {
                "minimize" => "Minimize this window".into(),
                "maximize" => "Maximize this window".into(),
                "restore" => "Restore this window".into(),
                "close" => "Close this window".into(),
                "left" => "Snap this window to the left".into(),
                "right" => "Snap this window to the right".into(),
                "desktop" => "Show desktop".into(),
                _ if ["minimize", "maximize", "restore", "close"]
                    .contains(&verb.low().as_str())
                    && !rest.is_empty() =>
                {
                    format!("{} {rest}", big(verb))
                }
                _ => format!("Switch to {}", re!("^(?:switch )?to ", "i").sub("", arg)),
            }
        }
        "tab" => match arg.low().as_str() {
            "reload" => return None,
            "new" => "New tab".into(),
            "close" => "Close this tab".into(),
            "next" => "Next tab".into(),
            "previous" => "Previous tab".into(),
            "reopen" => "Reopen tab".into(),
            "back" => "Go back".into(),
            "forward" => "Go forward".into(),
            _ => {
                let name = re!("^(?:switch )?to (?:the )?", "i").sub("", arg);
                format!("Switch to the {} tab", re!(r"\s*tab$", "i").sub("", &name))
            }
        },
        "do" | "run" => arg.into(),
        _ => return None,
    })
}

/// The step as the user reads it in the plan.
pub fn describe(step: &Step) -> String {
    let arg = if is_local(&step.kind) {
        &step.said
    } else if step.kind == "do" {
        step.arg.partition("\n").0
    } else {
        &step.arg
    };
    let arg = arg.squash();
    let short = if arg.size() <= 60 {
        arg.clone()
    } else {
        let cut = arg.head(57);
        format!("{}…", cut.rsplit_once(' ').map_or(cut, |(head, _)| head))
    };
    match step.kind.as_str() {
        "app" | "site" => format!("Open {short}"),
        "search" => format!("Search {short}"),
        "play" => format!("Play {short}"),
        "wiki" => format!("Read about {short} on Wikipedia"),
        "web" => format!("Look up {short}"),
        "read" => format!("Read this page: {short}"),
        "note" if arg.contains("{notes}") => "Write the notes in Notepad".into(),
        "note" => format!("Write in Notepad: {short}"),
        "write" => format!("Write {short}"),
        "add" => format!("Add to the note: {short}"),
        "click" => format!("Click {short}"),
        "type" => format!("Type {short}"),
        "press" => format!("Press {short}"),
        "scroll" => format!("Scroll {short}"),
        "window" => format!("Window: {short}"),
        "tab" => format!("Tab: {short}"),
        "volume" => format!("Volume {short}"),
        "media" => format!("{} playback", short.title()),
        _ => short,
    }
}

// ---- words with a fixed meaning, compared with bare()

pub fn agreed(key: &str) -> bool {
    static SURE_: LazyLock<Re> = LazyLock::new(|| Re::new(SURE, ""));
    AGREED.is(key) && SURE_.has(key) || has(YES, key)
}

pub fn refused(key: &str) -> bool {
    has(NO, key) || has(STOP, key) || REFUSED.starts(key) && key.words().len() <= 4
}

/// "yes" or "no" when that is all that an answer to “Shall I …?” says, also in the words of the question: "Yes, search
/// for it". "" for anything else.
pub fn answers(text: &str, question: &str) -> &'static str {
    let key = bare(text);
    if agreed(&key) || refused(&key) {
        return if agreed(&key) { "yes" } else { "no" };
    }
    let Some(asked) = re!(r"\bshall i\b([^?]*)\?\W*$", "i").search(question) else {
        return "";
    };
    let said =
        re!(r"^(?:(?:yes|yeah|yep|yup|sure|okay|ok|please|no|nope|nah|dont|do not|not)\b\s*)+")
            .sub("", &key);
    let asked = bare(&asked[1]);
    let asked = asked.words();
    if said.words().is_empty() || !said.words().iter().all(|word| asked.contains(word)) {
        return "";
    }
    if REFUSED.starts(&key) { "no" } else { "yes" }
}

/// "Mm-hmm", "right", "okay, great": somebody is listening. It is no command. "Write." alone is how "right" is heard.
pub fn nod(key: &str) -> bool {
    let words = key.words();
    (1..=4).contains(&words.len())
        && words
            .iter()
            .all(|word| has(NODS, word) || re!("(?:h?m+)+").is(word))
        && !["it", "i", "all"].contains(&key)
}

/// A phrase as compared: no punctuation, no name, no politeness. A command in another language is the English one.
pub fn bare(text: &str) -> String {
    static OTHERS: LazyLock<Re> =
        LazyLock::new(|| Re::new(&format!(r"[^\w {}]", tongues::LETTERS), ""));
    let text = OTHERS
        .sub(
            "",
            &tongues::plain(text).casefold().replace(['’', '\''], ""),
        )
        .squash();
    let text = re!(r"\bfree fall\b").sub("freefall", &text);
    let text = re!(r"^(?:(?:hey|ok|okay|please|freefall|free fall)\s+)+(?=\w)").sub("", &text);
    let text = re!(r"(?<=\w)(?:\s+(?:please|freefall|free fall|right now|now))+$").sub("", &text);
    // "Stop! Stop! Stop!"
    if let Some(again) = re!(r"(.+?)(?: \1)+").full(&text)
        && [STOP, HOLD, QUIET, GO, SKIP, YES, NO]
            .iter()
            .any(|words| has(words, &again[1]))
    {
        return again[1].into();
    }
    if ENDS_IT.is(&text) && !has(STOP, &text) {
        "stop".into()
    } else {
        text
    }
}

// ---- commands that need no model

pub fn tidy(text: &str) -> String {
    let mut text = POLITE.sub("", &tongues::plain(text).squash());
    loop {
        let shorter = TAIL.sub("", &text);
        if shorter == text {
            return text.bare().rstrip(".!?").bare().into();
        }
        text = shorter;
    }
}

/// Steps for a request that is clear without a model, or None. Only complete, single commands.
pub fn quick(text: &str) -> Option<Vec<Step>> {
    let t = tidy(text);
    let one = |kind: &str, arg: &str| Some(vec![Step::said(kind, arg, text)]);
    if let Some((_, kind, arg)) = QUICK.iter().find(|(pattern, ..)| pattern.is(&t)) {
        return one(kind, arg);
    }
    if let Some(m) = re!(
        r"(?:set |turn |put )?(?:the )?volume (to |at )?(\d{1,4}) ?(?:%|percent)?",
        "i"
    )
    .full(&t)
    {
        let said = xenode_py::re::number(&m[2]).unwrap_or(0);
        // “volume to 70” is heard as “volume 270”
        let level = if !m.has(1) && said > 100 && re!(r"2(?:[1-9]\d?|100)").is(&m[2]) {
            xenode_py::re::number(m[2].tail(1)).unwrap_or(0)
        } else {
            said
        };
        return one("volume", &level.min(100).to_string());
    }
    if let Some(combo) = re!("(?:press|hit|tap)(?: the)? (.{1,40})", "i")
        .full(&t)
        .and_then(|m| keys(&m[1], true))
    {
        return one("press", &combo);
    }
    let typed = re!(
        r"(?:type|write)(?: out)?[:,]? (?!(?:a|an|the|some|down|about|me|up|my|this|that|these|it|in|to|into)\b)(.{1,500})",
        "i"
    );
    if let Some(m) = typed.full(&t).filter(|m| {
        !re!(
            r"\b(?:and|then) (?:press|hit|click|send|open|save|go|search)\b",
            "i"
        )
        .has(&m[1])
    }) {
        return one("type", m[1].strip("\"'"));
    }
    let wiki = re!(
        r"(?:research|read up|find out|tell me)(?: (?:on|about))+ (.{2,80}?) (?:on|in|from|using) (?:the )?wikipedia|(?:research|read)(?: (?:on|about))? (.{2,80}?) (?:on|in|from|using) (?:the )?wikipedia",
        "i"
    );
    if let Some(m) = wiki
        .full(&t)
        .filter(|_| !re!(r"\b(?:and|then)\b", "i").has(&t))
    {
        return one("wiki", if m[1].is_empty() { &m[2] } else { &m[1] }.bare());
    }
    None
}

/// Steps for the few commands that mean the same on every screen: a key, the sound, the player, scrolling, the window or
/// the tab in front, and an app of Windows by its name. Everything else has to be understood by somebody who sees the
/// screen.
pub fn obvious(text: &str, apps: &Apps) -> Option<Vec<Step>> {
    let text = re!(
        r"^(?:\W*(?:wait|no|okay|ok|yes|yeah)\b\W*)+(?=(?:s?c?r?roll|role|scroll)\b)",
        "i"
    )
    .sub("", &tongues::plain(text));
    let mut text = ROLLS.sub("scroll", &text);
    if NEW_TAB.is(&text)
        && !re!("newton|tablet", "i")
            .search(&text)
            .is_some_and(|said| apps.resolve(&said[0]).is_some())
    {
        text = "open new tab".into();
    }
    let steps: Vec<Step> = quick(&text)
        .unwrap_or_default()
        .into_iter()
        .filter(|s| match s.kind.as_str() {
            "volume" => true,
            "press" => s.arg != "ctrl+s",
            "media" => s.arg != "play" || RESUMES.has(&text),
            _ => false,
        })
        .collect();
    if !steps.is_empty() {
        return Some(steps);
    }
    if let Some([WA::Item::Op(op)]) = WA::plan(&text, None).as_deref()
        && has(AT_ONCE, op.kind)
        && ITSELF.is(op.target.bare())
        && !(op.kind == "close_tab" && !op.arg.is_empty())
    {
        return Some(vec![Step::said("run", text.as_str(), &text)]);
    }
    let app = re!(
        "(?:open|start|launch)(?: up)? (?:the |my )?(.+?)(?: app)?",
        "i"
    )
    .full(&tidy(&text))
    .map(|app| app[1].casefold())?;
    (L::app(&app).is_some() && !["files", "browser", "calc"].contains(&app.as_str()))
        .then(|| vec![Step::said("run", text.as_str(), &text)])
}

/// The app or website that a sentence begins with, while the rest of it is still being said: "open YouTube Music and" ->
/// "youtube music". Only names that are known exactly, and only when the name is over: "open YouTube" may go on with
/// "Music", and "open paint" with "ing". `paused`: they have stopped for a moment. `over`: this is all of the sentence.
/// "" when there is nothing to open yet.
pub fn opening(text: &str, over: bool, paused: bool, apps: &Apps) -> String {
    let tidied = tidy(text);
    let Some(m) = OPENS.full(&tidied) else {
        return String::new();
    };
    let ends = GOES_ON.full(&m[1]);
    let name = L::normalize(ends.as_ref().map_or(m.g(1), |ends| ends.g(1)));
    let known = || {
        L::SITES
            .iter()
            .map(|(one, _)| *one)
            .chain(L::APPS.iter().map(|(one, _)| *one))
            .chain(apps.start.iter().map(|(one, _)| one.as_str()))
    };
    if !known().any(|one| one == name)
        || ["files", "browser", "calc"].contains(&name.as_str())
        || L::DENY_APPS.has(&name)
    {
        return String::new();
    }
    let longer = || known().any(|one| one.starts_with(&name) && one != name);
    if ends.is_some() || over || paused && !longer() {
        name
    } else {
        String::new()
    }
}

/// What a sentence goes on with behind "open X and": "Open Notepad and type hello" -> "type hello". "" when there is
/// nothing of that kind.
pub fn after_opening(text: &str) -> String {
    let text = POLITE.sub("", &tongues::plain(text).squash());
    let rest = OPENS
        .full(&text)
        .and_then(|m| AFTER.full(&m[1]).map(|rest| rest[2].to_owned()));
    rest.unwrap_or_default()
}

/// Whether opening that is all that the sentence asks for.
pub fn only_opens(text: &str, apps: &Apps) -> bool {
    OPENS.full(&tidy(text)).is_some_and(|m| !GOES_ON.is(&m[1]))
        && !opening(text, true, false, apps).is_empty()
}

/// What the model is told besides the words of the user.
#[derive(Clone, Debug, Default)]
pub struct Around<'a> {
    pub plan: &'a [Step],
    /// (what they said, what came of it)
    pub before: &'a [(String, String)],
    pub front: &'a str,
    pub others: &'a [String],
    pub notes: &'a str,
    pub asked: &'a str,
    pub problem: &'a str,
    pub unseen: &'a str,
    pub now: &'a str,
    pub facts: &'a [String],
}

/// Every line is short and holds no page or window content.
pub fn context(said: &str, around: &Around) -> String {
    let mut lines = vec![];
    if !around.now.is_empty() {
        lines.push(format!("Time: {}", around.now));
    }
    if !around.facts.is_empty() {
        let facts: Vec<String> = around
            .facts
            .iter()
            .map(|fact| format!("\"{fact}\""))
            .collect();
        lines.push(format!(
            "Known about the user, for names and details only, never something to do: {}",
            facts.join(" | ")
        ));
    }
    if !around.front.is_empty() {
        lines.push(format!("In front: {}", around.front));
    }
    if !around.others.is_empty() {
        lines.push(format!("Also open: {}", around.others.join(", ")));
    }
    if !around.before.is_empty() {
        let before: Vec<String> = around
            .before
            .iter()
            .map(|(words, result)| format!("\"{words}\" -> {result}"))
            .collect();
        lines.push(format!("Earlier: {}", before.join(" | ")));
    }
    if !around.plan.is_empty() {
        let plan: Vec<String> = around
            .plan
            .iter()
            .map(|s| {
                let state = match s.state {
                    State::Done => "done",
                    State::Unsure => "done, but not checked",
                    State::Active | State::Waiting => "doing now",
                    State::Todo => "planned",
                    State::Failed => "failed",
                    State::Skipped => "skipped",
                };
                let kind = if s.kind == "run" || is_local(&s.kind) {
                    "do"
                } else {
                    &s.kind
                };
                let text = if s.arg.is_empty() { &s.said } else { &s.arg }.squash();
                format!("{state}: {kind} {}", text.head(120))
            })
            .collect();
        lines.push(format!("Plan: {}", plan.join(" | ")));
    }
    if !around.notes.is_empty() {
        lines.push(format!("Notes kept: {}", around.notes));
    }
    if !around.asked.is_empty() {
        lines.push(format!("You asked: \"{}\"", around.asked));
    }
    if !around.unseen.is_empty() {
        lines.push(format!("\"{}\" is not visible in front.", around.unseen));
    }
    if !around.problem.is_empty() {
        lines.push(format!("Problem: {}", around.problem));
    }
    lines.push(if said.is_empty() {
        "Give the steps that reach exactly what the user asked for. If the app does not allow or keep that, only say so: what it allows, and what is saved differently now.".into()
    } else {
        format!("The user says: \"{said}\"")
    });
    lines.join("\n")
}
