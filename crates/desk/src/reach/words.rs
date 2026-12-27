//! What is said to numbers, to the grid, to a page that scrolls and to keys that are held.

use std::sync::LazyLock;
use xenode_mind::mind::{GO, HOLD};
use xenode_py::{Kind, Re, Str, url::int};

const UNITS: &[(&str, i64)] = &[
    ("zero", 0),
    ("null", 0),
    ("oh", 0),
    ("one", 1),
    ("won", 1),
    ("two", 2),
    ("to", 2),
    ("too", 2),
    ("three", 3),
    ("tree", 3),
    ("free", 3),
    ("four", 4),
    ("for", 4),
    ("fore", 4),
    ("five", 5),
    ("fife", 5),
    ("six", 6),
    ("sicks", 6),
    ("seven", 7),
    ("eight", 8),
    ("ate", 8),
    ("hate", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("thirteen", 13),
    ("fourteen", 14),
    ("fifteen", 15),
    ("sixteen", 16),
    ("seventeen", 17),
    ("eighteen", 18),
    ("nineteen", 19),
];
const TENS: &[(&str, i64)] = &[
    ("twenty", 20),
    ("thirty", 30),
    ("forty", 40),
    ("fifty", 50),
    ("sixty", 60),
    ("seventy", 70),
    ("eighty", 80),
    ("ninety", 90),
];
/// Which one of them. -1: the last.
const PLACES: &[(&str, i64)] = &[
    ("first", 1),
    ("second", 2),
    ("third", 3),
    ("fourth", 4),
    ("fifth", 5),
    ("sixth", 6),
    ("seventh", 7),
    ("eighth", 8),
    ("ninth", 9),
    ("tenth", 10),
    ("last", -1),
];

pub static HIDE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:hide|remove|close|clear|turn off|no more)(?: the| all| these| those)*(?: mouse)?(?: numbers?| grid)|hide (?:them|these|those)|none(?: of (?:them|those|these))?|no",
        "",
    )
});
pub static SHOW: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:show|display)(?: me)?(?: all| the)*(?: the)? numbers(?P<bar> on (?:the )?task ?bar)?(?: here| on (?:the )?(?:screen|window|page))?",
        "",
    )
});
pub static GRID: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:(?:show|open|display)(?: me)? )?(?:the |a )?(?:mouse ?)?grid(?: on)?(?: the| my)?(?P<rest>(?: [\w]+)*)",
        "",
    )
});
/// What follows “grid”: which screen, and which field on it.
pub static SCREEN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:(?:screen|monitor|display) (?P<a>\w+)|(?P<b>\w+) (?:screen|monitor|display))(?: (?P<n>[\w ]+))?",
        "",
    )
});
pub static HOW: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?P<how>double ?click|right ?click|click|tap|choose|pick|select|mark|number|move(?: the (?:mouse|pointer))?(?: to)?)?(?: on)?(?: (?:number|field))?\s*(?P<n>[\w ]*)",
        "",
    )
});
pub static PLACED: LazyLock<Re> = LazyLock::new(|| {
    let places: Vec<&str> = PLACES.iter().map(|one| one.0).collect();
    Re::new(
        &format!(
            r"(?:(?:play|open|click|tap|take|choose|pick|select|i mean|i meant|i want|its) )?(?:(?:the )?(?P<place>{})(?: one)?|(?:number )?(?P<n>[\w ]+))",
            places.join("|")
        ),
        "",
    )
});
pub static CLICK: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(double|right|)[ -]?(?:click|tap)(?: on)?\s+(.{1,80})",
        "i",
    )
});
pub static DRAG: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"drag(?: and drop)?\s+(.+?)\s+(?:to|into|onto|on|over)\s+(.+)",
        "i",
    )
});
/// From the marked place to here, or to a number.
pub static DROP: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:drag|drop)(?: it| that)?(?: here| there)?(?: to (?:number |field )?([\w ]+))?",
        "",
    )
});
/// From one number to another.
pub static BETWEEN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"drag (?:number )?(.+?) (?:to|onto|on|into) (?:number )?(.+)",
        "",
    )
});
pub static ROLL: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:start|keep|keep on|begin|go on)(?: with)? scrolling(?: the page)?(?: (?P<way>up|down)(?:wards?)?)?",
        "",
    )
});
pub static TURN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:scroll |go )?(?:the other way|(?P<way>up|down))(?: again)?",
        "",
    )
});
const KEY: &str = "(?:shift|control|ctrl|alt|option|windows|win)";
pub static HOLDING: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            "(?:hold|keep|press and hold)(?: down)?(?: the)? ({KEY}(?:(?: and| plus)?(?: the)? {KEY})*)(?: keys?)?(?: down| pressed)?"
        ),
        "",
    )
});
pub static RELEASE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            "(?:release|let go(?: of)?)(?: the)? ({KEY}(?:(?: and| plus)?(?: the)? {KEY})*|everything|all|all keys|it|keys?|them)(?: keys?)?"
        ),
        "",
    )
});
pub static PRESS: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"(?:press|hit|tap)(?: the)?\s+(.{1,40})", "i"));
pub static BIN: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:recycle bin|trash|bin)\b", "i"));

pub const MORE: &[&str] = &[
    "more numbers",
    "next numbers",
    "other numbers",
    "more",
    "the other numbers",
];
pub const BACK: &[&str] = &[
    "undo that",
    "undo",
    "undo it",
    "back",
    "go back",
    "one back",
    "previous",
];
pub const DROPS: &[&str] = &["drag", "drag here", "drag it here", "drop it here"];

const FASTER: &[&str] = &[
    "faster",
    "go faster",
    "scroll faster",
    "speed up",
    "quicker",
    "a bit faster",
];
const SLOWER: &[&str] = &[
    "slower",
    "go slower",
    "scroll slower",
    "slow down",
    "not so fast",
    "a bit slower",
];
const ENOUGH: &[&str] = &[
    "stop scrolling",
    "stop there",
    "stop here",
    "thats far enough",
];

/// What a page that scrolls by itself is to do after these words.
pub fn pace(key: &str) -> Option<&'static str> {
    [
        (GO, "go"),
        (HOLD, "hold"),
        (ENOUGH, "stop"),
        (SLOWER, "slower"),
        (FASTER, "faster"),
    ]
    .into_iter()
    .find(|(words, _)| words.contains(&key))
    .map(|one| one.1)
}

fn number(all: &[(&str, i64)], word: &str) -> Option<i64> {
    all.iter().find(|one| one.0 == word).map(|one| one.1)
}

/// Which one is meant by “first” or “last”.
pub fn place(word: &str) -> Option<i64> {
    number(PLACES, word)
}

/// “five three” and “fifty-three” are "53", “one hundred and twelve” is "112". "" when something else is said.
pub fn digits(text: &str) -> String {
    let mut said: Vec<i64> = vec![];
    let tens = |n: i64| TENS.iter().any(|one| one.1 == n);
    for word in text.words() {
        let n = if word.is_digit() && word.size() < 9 {
            int(word)
        } else {
            number(UNITS, word).or_else(|| number(TENS, word))
        };
        let last = said.last().copied();
        if word == "and" && last.is_some_and(|last| last >= 100) {
            continue;
        }
        if word == "hundred" && last.is_some_and(|last| 0 < last && last < 10) {
            said.extend(last.map(|last| last * 100));
            said.swap_remove(said.len() - 2);
            continue;
        }
        let Some(n) = n else {
            return String::new();
        };
        let one = 0 < n && n < 10;
        match said.last_mut() {
            Some(last)
                if *last >= 100 && *last % 100 == 0 && n < 100
                    || tens(*last) && one
                    || *last >= 100 && tens(*last % 100) && one =>
            {
                *last += n;
            }
            _ => said.push(n),
        }
    }
    said.iter().map(i64::to_string).collect()
}

/// The keys that these words name.
pub fn named(words: &str) -> Vec<&'static str> {
    Re::of(KEY, "")
        .all(words)
        .into_iter()
        .map(|word| match word {
            "control" | "ctrl" => "ctrl",
            "option" | "alt" => "alt",
            "windows" | "win" => "win",
            _ => "shift",
        })
        .collect()
}
