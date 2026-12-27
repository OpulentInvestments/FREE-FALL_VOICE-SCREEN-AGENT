//! Numbers and addresses that were heard as words, written as a person writes them: 348, 3:45, 207, example.com.
//!
//! Local rules only. "The second one", "no one" and small counts stay words. The guard that keeps codes on this PC
//! knows digits (`privacy::withheld`), so a code that was read out has to become digits before anything else sees it.

use std::sync::LazyLock;

use xenode_py::{Caps, Re, Str, re, re::escape};

pub const UNITS: &[(&str, i64)] = &[
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
];

pub const TEENS: &[(&str, i64)] = &[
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

pub const TENS: &[(&str, i64)] = &[
    ("twenty", 20),
    ("thirty", 30),
    ("forty", 40),
    ("fifty", 50),
    ("sixty", 60),
    ("seventy", 70),
    ("eighty", 80),
    ("ninety", 90),
];

pub const SCALES: &[(&str, i64)] = &[
    ("thousand", 1000),
    ("million", 1000000),
    ("billion", 1000000000),
];

pub const ZERO: &[&str] = &["zero", "oh", "o"];

pub const MORE: &[(&str, i64)] = &[("double", 2), ("triple", 3)];

pub static WORD: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|thousand|million|billion|zero|oh|o|double|triple|hundred|point|and|a(?=[\s-]+(?:hundred|thousand)\b))\b",
        "i",
    )
});

pub const ORDINAL: &str = r"(?:first|second|third|fourth|fifth|sixth|seventh|eighth|ninth|\w+(?:teenth|tieth)|tenth|eleventh|twelfth|hundredth)\b";

pub static CLOCK: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:at|by|until|till|before|after|around|from|to|for)\s+$",
        "i",
    )
});

pub static DAY: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\s*(?:[ap]\.?\s?m\b|in the (?:morning|afternoon|evening)|at night|tonight|sharp\b)",
        "i",
    )
});

pub static NO_CLOCK: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\s*(?:percent|per cent|%|dollars|euros|pounds|rupees|degrees|people|units|meters|metres|kilometers|kilometres|miles)",
        "i",
    )
});

pub const ENDS: &[&str] = &[
    "com", "org", "net", "edu", "gov", "io", "ai", "co", "uk", "de", "fr", "eu", "tv", "dev",
];

/// they are words as well: only where the sentence stops
pub const ENDS_TOO: &[&str] = &["in", "me", "us", "it", "app", "info"];

pub const NOT_A_NAME: &[&str] = &[
    "a", "address", "an", "and", "are", "at", "black", "blue", "browse", "browser", "buy",
    "called", "check", "find", "for", "from", "go", "green", "he", "her", "his", "i", "in", "into",
    "is", "it", "like", "look", "love", "my", "named", "of", "on", "open", "or", "our", "page",
    "please", "red", "search", "see", "she", "show", "sign", "site", "that", "the", "their",
    "then", "they", "this", "to", "use", "using", "via", "visit", "was", "we", "web", "website",
    "white", "with", "www", "you", "your",
];

pub const HOST: &str = r"[\w-]+(?:\s+dot\s+[\w-]+)*";

fn value(table: &[(&str, i64)], word: &str) -> Option<i64> {
    table.iter().find(|(one, _)| *one == word).map(|(_, n)| *n)
}

type Number = (i64, usize);

fn below_100(words: &[String], n: usize) -> Option<Number> {
    let word = words.get(n)?;
    if let Some(ten) = value(TENS, word) {
        return Some(match words.get(n + 1).and_then(|next| value(UNITS, next)) {
            Some(unit) => (ten + unit, n + 2),
            None => (ten, n + 1),
        });
    }
    value(TEENS, word)
        .or_else(|| value(UNITS, word))
        .map(|value| (value, n + 1))
}

/// What follows a hundred or a thousand: "and seven", "seven".
fn after(words: &[String], n: usize) -> usize {
    n + words.get(n).is_some_and(|word| word == "and") as usize
}

fn below_1000(words: &[String], n: usize) -> Option<Number> {
    let found = if words.get(n).is_some_and(|word| word == "a") {
        (1, n + 1)
    } else {
        below_100(words, n)?
    };
    if words.get(found.1).is_some_and(|word| word == "hundred") {
        let (value, n) = (found.0 * 100, found.1 + 1);
        return Some(match below_100(words, after(words, n)) {
            Some(rest) => (value + rest.0, rest.1),
            None => (value, n),
        });
    }
    Some(found)
}

/// (value, where it ends) of the number that begins at word n, or None.
fn cardinal(words: &[String], mut n: usize) -> Option<Number> {
    let (mut total, mut last, mut found) = (0, 1_000_000_000_000, Some(below_1000(words, n)?));
    while let Some((value_, end)) = found {
        let scale = words
            .get(end)
            .and_then(|word| value(SCALES, word))
            .filter(|scale| *scale < last);
        let Some(scale) = scale else {
            return Some(if value_ < last {
                (total + value_, end)
            } else {
                (total, n)
            });
        };
        (total, last, n) = (total + value_ * scale, scale, end + 1);
        found = below_1000(words, after(words, n));
    }
    Some((total, n))
}

/// (value, words, "point" stands before it)
struct Item {
    value: i64,
    words: Vec<String>,
    point: bool,
}

/// How a row of numbers is written, or None when it stays as it is.
fn written(items: &[Item], joined: bool, before: &str, after: &str) -> Option<String> {
    let values: Vec<i64> = items.iter().map(|item| item.value).collect();
    let digits = |values: &[i64]| values.iter().map(i64::to_string).collect::<String>();
    static ORDINALS: LazyLock<Re> =
        LazyLock::new(|| Re::new(&format!(r"[\s-]+(?:and\s+)?{ORDINAL}"), "i"));
    if ORDINALS.starts(after) {
        return None; // the twenty-fourth
    }
    let points = items.iter().filter(|item| item.point).count();
    if points > 0 {
        if items.len() < 2 || !items[1].point || points > 1 || values[1..].iter().any(|v| *v > 99) {
            return None;
        }
        return Some(format!("{}.{}", values[0], digits(&values[1..])));
    }
    if let [Item { value, words, .. }] = items {
        const MILLION: i64 = 1_000_000;
        if *value >= MILLION && value % MILLION == 0 && *value < 1000 * MILLION {
            return Some(format!("{} million", value / MILLION));
        }
        let one = words.iter().map(String::as_str).collect::<Vec<_>>();
        return (*value >= 10 && one != ["a", "hundred"] && one != ["a", "thousand"])
            .then(|| value.to_string());
    }
    if values.iter().any(|v| *v > 99) {
        return Some(
            values
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    let (hour, minutes) = (values[0], &values[1..]);
    let clock = match minutes {
        [m] => (10..60).contains(m),
        [zero, m] => *zero == 0 && (1..10).contains(m),
        _ => false,
    };
    if (CLOCK.has(before) || DAY.starts(after))
        && !NO_CLOCK.starts(after)
        && hour > 0
        && hour
            <= if re!(r"\bat\s+$", "i").has(before) {
                23
            } else {
                12
            }
        && clock
    {
        return Some(format!("{hour}:{}", digits(minutes)));
    }
    if items.len() == 2
        && (values.iter().all(|v| *v < 10) || joined && values.iter().all(|v| v % 10 == 0))
    {
        return None; // "one two", "fifty-fifty"
    }
    Some(digits(&values))
}

/// The text with its numbers as digits.
pub fn numerals(text: &str) -> String {
    let found: Vec<Caps> = WORD.iter(text).collect();
    let (mut out, mut done, mut from) = (String::new(), 0, 0);
    while from < found.len() {
        let mut to = from + 1;
        while to < found.len() && re!(r"\s+|-").is(&text[found[to - 1].end()..found[to].start()]) {
            to += 1;
        }
        let run = &found[from..to];
        from = to;
        let words: Vec<String> = run.iter().map(|m| m[0].low()).collect();
        let small = |n: usize| words.get(n).and_then(|word| value(UNITS, word));
        let zero = |n: usize| {
            words
                .get(n)
                .is_some_and(|word| ZERO.contains(&word.as_str()))
        };
        let mut n = 0;
        while n < run.len() {
            let (start, mut items, mut end) = (n, Vec::<Item>::new(), n);
            while n < run.len() {
                let point = words[n] == "point" && !items.is_empty();
                let at = n + point as usize;
                let more = words.get(at).and_then(|word| value(MORE, word));
                if let Some(times) = more.filter(|_| small(at + 1).is_some() || zero(at + 1)) {
                    let value = small(at + 1).unwrap_or(0);
                    items.push(Item {
                        value,
                        words: words[at..at + 2].to_vec(),
                        point,
                    });
                    items.extend((1..times).map(|_| Item {
                        value,
                        words: vec![],
                        point: false,
                    }));
                    n = at + 2;
                } else if zero(at) && (!items.is_empty() || words[at] == "zero") {
                    items.push(Item {
                        value: 0,
                        words: words[at..at + 1].to_vec(),
                        point,
                    });
                    n = at + 1;
                } else if let Some((value, last)) = cardinal(&words, at) {
                    items.push(Item {
                        value,
                        words: words[at..last].to_vec(),
                        point,
                    });
                    n = last;
                } else {
                    break;
                }
                end = n;
            }
            if items.is_empty() {
                n += 1;
                continue;
            }
            let (a, b) = (run[start].start(), run[end - 1].end());
            if let Some(new) = written(&items, text[a..b].contains('-'), &text[..a], &text[b..]) {
                out += &text[done..a];
                out += &new;
                done = b;
            }
        }
    }
    let text = out + &text[done..];
    let digit = |word: &str| value(UNITS, &word.low()).map_or(word.to_owned(), |n| n.to_string());
    static SMALL: LazyLock<String> = LazyLock::new(|| {
        UNITS
            .iter()
            .map(|(word, _)| *word)
            .collect::<Vec<_>>()
            .join("|")
    });
    static PERCENT: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(r"\b({SMALL})(?= (?:percent|per cent|%))", SMALL = *SMALL),
            "i",
        )
    });
    static SUM: LazyLock<Re> = LazyLock::new(|| {
        let small = &*SMALL;
        Re::new(
            &format!(
                r"\b({small}|\d[\d.]*)( (?:times|plus|minus|divided by|multiplied by) )({small}|\d+(?:\.\d+)?)\b(?! times\b(?! (?:{small}|\d)))"
            ),
            "i",
        )
    });
    let mut text = PERCENT.sub_with(&text, 0, |m| digit(&m[1]));
    for _ in 0..4 {
        // two plus two plus two
        text = SUM.sub_with(&text, 0, |m| {
            format!("{}{}{}", digit(&m[1]), &m[2], digit(&m[3]))
        });
    }
    text
}

/// (start, end, address) for the "dot" at this match, or None.
fn host(text: &str, m: &Caps) -> Option<(usize, usize, String)> {
    static TAIL: LazyLock<Re> = LazyLock::new(|| Re::new(&format!(r"\s+({HOST})"), "i"));
    let tail = TAIL.matches(m.after())?;
    let parts = re!(r"\s+dot\s+", "i").split(tail.g(1));
    let end = m.end() + tail.end();
    let last = parts.last()?.low();
    if !ENDS.contains(&last.as_str())
        && !(ENDS_TOO.contains(&last.as_str())
            && re!(r"\s*(?:[.,!?;]|$|and\b|please\b)").starts(&text[end..]))
    {
        return None;
    }
    let before = re!(r"(?:[\w-]+\s+){1,4}$").search(m.before())?;
    let names = before[0].words();
    let first = if names.last()?.low() == "www" {
        1
    } else {
        match names
            .iter()
            .rev()
            .position(|name| NOT_A_NAME.contains(&name.low().as_str()))
        {
            Some(0) => return None,
            // nothing marks where the name begins: only its last word
            first => first.unwrap_or(1).min(3),
        }
    };
    let names = &names[names.len() - first..];
    let whole = format!(
        r"{}\s+$",
        names
            .iter()
            .map(|name| escape(name))
            .collect::<Vec<_>>()
            .join(r"\s+")
    );
    let start = Re::of(&whole, "").search(m.before())?.start();
    Some((
        start,
        end,
        format!("{}.{}", names.concat().low(), parts.join(".").low()),
    ))
}

/// "todo MVC dot com" is todomvc.com, "anna at example dot org" is anna@example.org.
pub fn addresses(text: &str) -> String {
    let (mut text, mut at) = (text.to_owned(), 0);
    loop {
        let Some(m) = re!(r"\bdot\b", "i").search_from(&text, at) else {
            return text;
        };
        let Some((mut start, end, mut name)) = host(&text, &m) else {
            at = m.end();
            continue;
        };
        let person = re!(
            r"([\w-]+(?:\s+(?:dot|underscore|dash|hyphen)\s+[\w-]+)*)\s+at(?:\s+sign)?\s+$",
            "i"
        )
        .search(&text[..start]);
        if let Some(person) = person.filter(|person| {
            re!(r"\bdot\b|\bunderscore\b|\bdash\b|\d", "i").has(&person[1])
                || re!(r"\be?-?mail\b|\baddress\b|\blog ?in\b|\buser ?name\b", "i")
                    .has(&text[..start])
                || re!(r"\W*(?:(?:no|nope|yes|it's|it is|that's)\W+)*", "i").is(person.before())
                    && !re!(r"\w").has(&text[end..])
        }) {
            let mut who = person[1].to_owned();
            for (word, sign) in [("dot", "."), ("underscore", "_"), ("dash|hyphen", "-")] {
                who = Re::of(&format!(r"\s+(?:{word})\s+"), "i").sub(sign, &who);
            }
            start = person.start();
            name = format!("{}@{name}", who.low());
        }
        at = start + name.len();
        text = format!("{}{name}{}", &text[..start], &text[end..]);
    }
}
