//! What somebody wants to have played, and what there is to play on a page: by its name, by its place, or the whole list.

use std::sync::LazyLock;

use xenode_py::{
    Re, Str, difflib, re,
    text::combining,
    text::normal,
    unique,
    url::{Url, parse_qs, unquote},
};

use crate::{
    launcher::{self as L, Apps},
    likeness::{bones, sounds},
    mind,
    names::{alike, sound},
    numerals::numerals,
    router::{self, Plan, polite_tail},
    rows::{BUTTON, LINK, Rect, Row, inside},
    window::Area,
};

pub const TYPES: &[(&str, &str)] = &[
    ("song", "song"),
    ("track", "song"),
    ("tune", "song"),
    ("music", "song"),
    ("video", "video"),
    ("clip", "video"),
    ("movie", "movie"),
    ("film", "movie"),
    ("trailer", "video"),
    ("playlist", "playlist"),
    ("list", "playlist"),
    ("mix", "playlist"),
    ("album", "album"),
    ("record", "album"),
    ("episode", "episode"),
    ("podcast", "episode"),
    ("one", ""),
    ("result", ""),
    ("item", ""),
    ("entry", ""),
    ("title", ""),
    ("thing", ""),
    ("option", ""),
];

pub static TYPE: LazyLock<String> = LazyLock::new(|| format!("(?:{})", keys(TYPES).join("|")));

pub const PLACES: &[(&str, i64)] = &[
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
    ("eleventh", 11),
    ("twelfth", 12),
    ("top", 1),
    ("last", -1),
    ("bottom", -1),
];

pub const COUNTS: &[(&str, i64)] = &[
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

pub static PLACE: LazyLock<String> = LazyLock::new(|| {
    format!(
        r"(?:(?P<place>{})|(?P<digits>\d{{1,2}})(?:st|nd|rd|th))",
        keys(PLACES).join("|")
    )
});

pub const SITES: &[(&str, &str)] = &[
    ("youtube music", "youtube music"),
    ("yt music", "youtube music"),
    ("ytmusic", "youtube music"),
    ("youtube", "youtube"),
    ("yt", "youtube"),
    ("spotify", "spotify"),
    ("soundcloud", "soundcloud"),
    ("apple music", "apple music"),
];

pub const SURFACE: &str = "(?:screen|page|web ?page|web ?site|site|window|tab|list|playlist|album|channel|(?:search )?results?)";

pub const SEEN: &str = "(?:(?:that|which)(?:'s| is| are| you(?: can)? see| i(?: can)? see| i am looking at| i'm looking at| (?:is|are) shown)?|i(?: can)? see|you(?: can)? see|shown|visible)";

pub static POINTS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"[\s,]+(?:{SEEN}\s+)?(?:(?:on|from|in|off)\s+(?:the|my|this|that|these|those)\s+(?:open |current |same )?{SURFACE}|on screen|(?:right |over |up |down )(?:here|there)|in front of me)$|[\s,]+{SEEN}(?:\s+here)?$"
        ),
        "i",
    )
});

/// "Midnight Rain here" points. In "Wish You Were Here" the word belongs to the name.
pub static HERE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?<!\bwere)(?<!\bare)(?<!\bis)(?<!\bwas)(?<!\bam)(?<!\bbe)(?<!\bbeen)(?<!\bof)(?<!\bfrom)(?<!\bget)(?<!\bout)(?<!\bcome)(?<!\bstay)(?<!\bstill)(?<!\bnot)(?<!\bup)(?<!\bdown)(?<!'re)(?<!'m)(?<!\byou)(?<!\bme)(?<!\bnobody)\s+here$",
        "i",
    )
});

pub static SITE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"\s+(?:on|in|using|from|with|at)\s+(?:the\s+|my\s+)?({})(?:\s+(?:app|website|site|page))?$",
            keys(SITES).join("|")
        ),
        "i",
    )
});

pub static BROWSER: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\s+(?:on|in|using|with)\s+(?:the\s+|my\s+)?(?:microsoft\s+)?(?:edge|browser)(?:\s+browser)?$",
        "i",
    )
});

pub static OPENS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?:open|launch|start|go to)\s+(?:up\s+)?(?:the\s+)?({})(?:\s+(?:app|website|site))?(?:\s+(?:on|in|using|with)\s+(?:the\s+|my\s+)?(?:microsoft\s+)?(?:edge|browser)(?:\s+browser)?)?\s*,?\s+(?:and then|and|then)\s+(play\s+.+)",
            keys(SITES).join("|")
        ),
        "i",
    )
});

pub const ACTS: &str = r"(?:open|send|delete|type|play|search|click|launch|switch|pause|stop|close|turn|set|make|show|tell|write|note|put|go to|skip|read|find|add|save|create)\b";

pub static MORE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(r"[,;]?\s(?:and|then)\s+(?:then\s+)?{ACTS}|,?\sthen\b"),
        "i",
    )
});

/// "Playhousewife." is "Play Housewife", and "Play the song. Yellow." is one sentence with a little pause.
pub static GROWN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^play(?!(?:s|ed|ing|ers?|lists?|backs?|ful|grounds?|offs?|stations?|houses?|time|books?|boys?|mates?|able|wrights?|pens?|things?|rooms?)\b)(?=[a-z]{3})",
        "i",
    )
});

pub static PAUSED: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"^(play(?:\s+(?:the|this|that)\s+{TYPE})?)[.,:;]\s+(?!{ACTS})",
            TYPE = *TYPE
        ),
        "i",
    )
});

pub const ADDRESS: &[(&str, &str)] = &[
    ("watch", "video"),
    ("video", "video"),
    ("videos", "video"),
    ("shorts", "video"),
    ("clip", "video"),
    ("clips", "video"),
    ("reel", "video"),
    ("reels", "video"),
    ("movie", "video"),
    ("movies", "video"),
    ("talks", "video"),
    ("track", "song"),
    ("tracks", "song"),
    ("song", "song"),
    ("songs", "song"),
    ("album", "album"),
    ("albums", "album"),
    ("playlist", "playlist"),
    ("playlists", "playlist"),
    ("sets", "playlist"),
    ("episode", "episode"),
    ("episodes", "episode"),
    ("podcast", "episode"),
    ("show", "episode"),
    ("artist", "artist"),
    ("artists", "artist"),
    ("channel", "artist"),
    ("user", "artist"),
    ("c", "artist"),
];

pub const MANY: &[&str] = &["playlist", "album"];

pub static SPAN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\d+ (?:hours?|minutes?|seconds?)(?:, \d+ (?:minutes?|seconds?))*",
        "",
    )
});

pub static AGE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\s+\d+ (?:second|minute|hour|day|week|month|year)s? ago$",
        "",
    )
});

pub static CONTROL: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:\(.*\)|all|next|button|video|audio|trailer|preview|music|song|now|later|playlist|album|movie|episode|clip|queue|/.*|pause\b.*|or pause\b.*|on (?:tv|another device)|from (?:the )?(?:beginning|start))$",
        "i",
    )
});

pub const SORTS: &[(&str, &str)] = &[
    ("song", "song"),
    ("single", "song"),
    ("music video", "video"),
    ("video", "video"),
    ("album", "album"),
    ("ep", "album"),
    ("playlist", "playlist"),
    ("episode", "episode"),
    ("podcast", "episode"),
    ("artist", "artist"),
    ("station", "playlist"),
];

pub static BRACKETS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\s*[(\[【][^)\]】]*[)\]】]", ""));

pub static WITH: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"\s+(?:ft|feat|featuring|with)\b\.?\s.*$", "i"));

pub const SMALL: &[(&str, &str)] = &[
    ("one", "1"),
    ("two", "2"),
    ("three", "3"),
    ("four", "4"),
    ("five", "5"),
    ("six", "6"),
    ("seven", "7"),
    ("eight", "8"),
    ("nine", "9"),
];

/// seconds for a page that was just opened to show something
pub const PATIENCE: f64 = 6.0;

/// seconds in which the music has to start
pub const PROOF: f64 = 12.0;

/// and as long as this when an advertisement comes first
pub const ADVERT: f64 = 90.0;

pub static AD: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:sponsored|advertisement|my ad cent(?:er|re)|why this ad|visit advertiser|ad \d+ of \d+|ad ends? in)\b",
        "i",
    )
});

pub static SKIP: LazyLock<Re> =
    LazyLock::new(|| Re::new("skip(?: (?:the )?(?:ads?|advertisement))?", "i"));

pub static SIGN_IN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:sign (?:in|up)|log ?in|free account|create an account|subscribe to|start (?:your )?free trial|get premium)\b",
        "i",
    )
});

pub const MISSING: &str = "I can't find “{}” on this page. Shall I search for it?";

pub static FULL: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:(?:enter|go|view|open|show|watch|toggle|switch)(?: (?:in|to|into))? )?full[ -]?screen(?: mode| view)?(?: \([^)]{1,12}\)| keyboard shortcut .{1,12})?",
        "i",
    )
});

fn keys<T>(table: &[(&'static str, T)]) -> Vec<&'static str> {
    table.iter().map(|(key, _)| *key).collect()
}

fn find_in<T: Copy>(table: &[(&str, T)], key: &str) -> Option<T> {
    let key = key.low();
    table
        .iter()
        .find(|(one, _)| *one == key)
        .map(|(_, value)| *value)
}

fn kind_of(word: &str) -> String {
    find_in(TYPES, word).unwrap_or("").into()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    /// What it is called or who sings it. "" when only its place was said, or "this".
    pub title: String,
    /// 1 is the first one, -1 the last one.
    pub nth: i64,
    /// song, video, movie, playlist, album or episode, if they said so
    pub kind: String,
    /// The words point at the screen.
    pub here: bool,
    /// A site that was named.
    pub site: String,
    /// Anything of that kind will do.
    pub some: bool,
}

/// What somebody wants to have played. None for anything else, also for a plain "play", which goes on with what was playing.
pub fn wish(text: &str) -> Option<Wish> {
    let plain = re!(r#"["“”]"#).sub("", text);
    let said = polite_tail(router::POLITE.sub("", plain.bare()).bare().rstrip(".!?"));
    let said = re!(r"\s+for me$", "i").sub("", &said).replace('’', "'");
    let mut said = PAUSED.sub(r"\1 ", &GROWN.sub("play ", &said));
    let mut opened = String::new();
    if let Some(m) = OPENS.full(&said) {
        opened = find_in(SITES, &m[1]).unwrap_or("").into();
        let rest = m[2].to_owned();
        said = rest;
    }
    static AGAIN: LazyLock<Re> = LazyLock::new(|| Re::new(&format!(r"[.;]\s+{ACTS}"), "i"));
    let m = re!(r"play\s+(.{1,200})", "i").full(&said)?;
    if text.contains('\n') || MORE.has(&m[1]) || AGAIN.has(&m[1]) {
        return None;
    }
    let (mut rest, mut here, mut site) = (m[1].strip(" .,!?").to_owned(), false, opened.clone());
    loop {
        let cut = if let Some(m) = SITE.search(&rest) {
            site = find_in(SITES, &m[1]).unwrap_or("").into();
            m.start()
        } else if let Some(m) = BROWSER.search(&rest) {
            m.start()
        } else if let Some(m) = POINTS.search(&rest).or_else(|| HERE.search(&rest)) {
            here = true;
            m.start()
        } else {
            break;
        };
        rest.truncate(cut);
    }
    static WHICH: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(r",?\s+(?:the|that)\s+{}\s+(by|from)\s+", *TYPE),
            "i",
        )
    });
    let rest = WHICH.sub(r" \1 ", &rest);
    if re!(r"(?:the\s+)?(?:next|previous)(?:\s+\w+)?|(?:(?:it|that|this)(?:\s+\w+)?\s+)?again|(?:a|the)\s+games?\b.*|on", "i").is(&rest) {
        return None;
    }
    let found = place(&rest)
        .or_else(|| whole(&rest))
        .or_else(|| any(&rest))
        .unwrap_or_else(|| named(&rest));
    let last = Wish {
        nth: -1,
        kind: "song".into(),
        here: true,
        ..Wish::default()
    };
    if !here && found.title.is_empty() && found.nth == 0 && !found.here && !found.some
        || found == Wish::default()
        || found == last && !here
    {
        return None; // "play the music", "play the last song": that is for the player
    }
    if !opened.is_empty() && (here || found.here) {
        return None; // the page has to be opened first
    }
    Some(Wish {
        here: found.here || here,
        site,
        some: found.some && !here,
        ..found
    })
}

/// "The second one", "song number four", "the first of these videos".
fn place(rest: &str) -> Option<Wish> {
    static PLACED: LazyLock<Re> = LazyLock::new(|| {
        let (place, kind) = (&*PLACE, &*TYPE);
        Re::new(
            &format!(
                r"(?:the\s+)?{place}(?:\s+(?P<type>{kind}))?(?:\s+from\s+the\s+top)?(?:\s+of\s+(?:these|those|them|the)(?:\s+(?P<many>{kind})s)?)?"
            ),
            "i",
        )
    });
    static NUMBERED: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?:the\s+)?(?:(?P<type>{})\s+)?number\s+(?P<n>\d{{1,2}}|{})",
                *TYPE,
                keys(COUNTS).join("|")
            ),
            "i",
        )
    });
    let number = |text: &str| xenode_py::re::number(text);
    if let Some(m) = PLACED.full(rest) {
        let kind = if m.n("type").is_empty() {
            m.n("many")
        } else {
            m.n("type")
        };
        return Some(Wish {
            nth: number(m.n("digits"))
                .or_else(|| find_in(PLACES, m.n("place")))
                .unwrap_or(0),
            kind: kind_of(kind),
            here: true,
            ..Wish::default()
        });
    }
    let m = NUMBERED.full(rest)?;
    Some(Wish {
        nth: number(m.n("n"))
            .or_else(|| find_in(COUNTS, m.n("n")))
            .unwrap_or(0),
        kind: kind_of(m.n("type")),
        here: true,
        ..Wish::default()
    })
}

/// "This playlist", "it", "all of these songs".
fn whole(rest: &str) -> Option<Wish> {
    static ONE: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?:this|that)\s+(?:whole\s+|entire\s+)?({})|the\s+(?:whole\s+|entire\s+)?(playlist|list|album|podcast)",
                *TYPE
            ),
            "i",
        )
    });
    static ALL: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?:all|everything)(?:\s+of)?(?:\s+(?:the|these|those|them|this|it))?(?:\s+{}s?)?",
                *TYPE
            ),
            "i",
        )
    });
    let here = |kind: String| {
        Some(Wish {
            kind,
            here: true,
            ..Wish::default()
        })
    };
    if re!("(?:it|this|that|these|those)", "i").is(rest) {
        return here(String::new());
    }
    if let Some(m) = ONE.full(rest) {
        return here(kind_of(if m[1].is_empty() { &m[2] } else { &m[1] }));
    }
    if ALL.is(rest) {
        return here("playlist".into());
    }
    let m = re!(
        r"(?:the\s+)?(?:(music|song|video|movie|film|track)s?|audio)",
        "i"
    )
    .full(rest)?;
    Some(Wish {
        kind: find_in(TYPES, &m[1]).unwrap_or("song").into(),
        ..Wish::default()
    })
}

/// "Some music", "a song by Tara Quill", "something else".
fn any(rest: &str) -> Option<Wish> {
    static SOME: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?:(?:some|any|an?)(?:\s+(?:other|good|nice|different|new|random|more|of\s+the))*\s+(?P<type>{})(?P<many>s?)|something|anything)(?:\s+(?:else|nice|good|different|new))*(?:\s+(?:by|from|of|about|with)\s+(?P<by>.+))?",
                *TYPE
            ),
            "i",
        )
    });
    if re!(r"(?:a|any|some)\s+games?\b.*", "i").is(rest) {
        return Some(Wish::default());
    }
    if let Some(m) = SOME.full(rest) {
        let kind = m.n("type").low();
        return Some(Wish {
            title: clean(m.n("by")),
            kind: if kind == "music" {
                String::new()
            } else {
                kind_of(&kind)
            },
            some: true,
            ..Wish::default()
        });
    }
    let m = re!(r"some\s+(.+)", "i").full(rest)?;
    Some(Wish {
        title: clean(&m[1]),
        some: true,
        ..Wish::default()
    })
}

/// "The song called Midnight Rain", "that video Midnight Rain", "Midnight Rain".
fn named(rest: &str) -> Wish {
    static CALLED: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?P<which>the|this|that|a|an)\s+(?P<type>{})\s+(?:(?:that(?:'s|\s+is)\s+|which\s+is\s+)?(?:called|named|titled)\s+|that\s+says\s+|with\s+the\s+(?:name|title)\s+)?(?:(?:by|from|of|about)\s+)?(?P<title>.+)",
                *TYPE
            ),
            "i",
        )
    });
    static BEHIND: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(r"(?P<which>the)\s+(?P<title>.+?)\s+(?P<type>{})", *TYPE),
            "i",
        )
    });
    static LATEST: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?:the\s+)?(?P<title>(?:latest|newest|new|most\s+recent)\s+(?P<type>{})\s+(?:of|from|by)\s+.+)",
                *TYPE
            ),
            "i",
        )
    });
    let Some(m) = CALLED.full(rest).or_else(|| BEHIND.full(rest)) else {
        let m = LATEST.full(rest);
        return Wish {
            title: clean(m.as_ref().map_or(rest, |m| m.n("title"))),
            kind: m.map_or(String::new(), |m| kind_of(m.n("type"))),
            ..Wish::default()
        };
    };
    let kind = kind_of(m.n("type"));
    Wish {
        title: clean(m.n("title")),
        here: ["this", "that"].contains(&m.n("which").low().as_str()) || kind.is_empty(),
        kind,
        ..Wish::default()
    }
}

fn clean(title: &str) -> String {
    title.strip(" .,!?\"“”").squash()
}

fn query_of(url: &Url) -> Vec<(String, Vec<String>)> {
    parse_qs(&url.query)
}

fn asked<'a>(query: &'a [(String, Vec<String>)], name: &str) -> Option<&'a Vec<String>> {
    query
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, values)| values)
}

/// What a link leads to, told from its address: a song, video, playlist, album, episode, the artist, an ad, or "" for anything else.
pub fn sort(address: &str) -> &'static str {
    let whole = if address.contains("://") {
        address.to_owned()
    } else {
        format!("https://{address}")
    };
    let Some(url) = Url::split(&whole) else {
        return "";
    };
    let host = url.hostname();
    let host = host.without_start("www.");
    let path = url.path.low();
    let path: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let query = query_of(&url);
    let has = |name: &str| asked(&query, name).is_some();
    if re!(r"(?:^|\.)(?:doubleclick|googleadservices|googlesyndication)\.|(?:^|\.)ads?\.").has(host)
        || path.iter().any(|part| ["aclk", "pagead"].contains(part))
    {
        return "ad";
    }
    let (Some(first), Some(last)) = (path.first(), path.last()) else {
        return "";
    };
    if path
        .iter()
        .any(|part| ["search", "login", "signup", "hashtag"].contains(part))
    {
        return "";
    }
    if first.starts_with('@') {
        return if path.len() == 1 { "artist" } else { "" };
    }
    if has("v") && *first == "watch" {
        return if host.starts_with("music.") {
            "song"
        } else {
            "video"
        };
    }
    if has("list") && *last == "playlist" {
        return "playlist";
    }
    let known = |word: &str| {
        ADDRESS
            .iter()
            .find(|(one, _)| *one == word)
            .map(|(_, kind)| *kind)
    };
    for pair in path.windows(2) {
        if let Some(kind) =
            known(pair[0]).filter(|_| known(pair[1]).is_none() && !pair[1].contains(':'))
        {
            return if kind == "album" && has("i") {
                "song"
            } else {
                kind
            };
        }
    }
    if *first == "browse" && last.starts_with("mpre") {
        return "album";
    }
    if re!(r"\d{6,}").is(last) && re!(r"vid|vimeo|tube|tv\b").has(host) {
        "video"
    } else {
        ""
    }
}

/// One thing has several links, which differ in what was only added to the address.
fn spot(address: &str) -> Vec<String> {
    let url = Url::split(address).unwrap_or_default();
    let query = query_of(&url);
    let names: &[&str] = if asked(&query, "v").is_some() {
        &["v"]
    } else {
        &["list", "i"]
    };
    let mut out = vec![url.hostname(), url.path.rstrip("/").to_owned()];
    out.extend(names.iter().map(|name| {
        asked(&query, name)
            .and_then(|all| all.first())
            .cloned()
            .unwrap_or_default()
    }));
    out
}

/// Whether the player holds what was pressed, also while it still shows an advertisement: the address of the page tells. `before` and `now`: that
/// address before the press, and after it.
pub fn loaded(one: &Piece, before: &str, now: &str) -> bool {
    if one.title.is_empty() {
        return true; // it is the player of this very page
    }
    let list = |address: &str| {
        let query = query_of(&Url::split(address).unwrap_or_default());
        asked(&query, "list").cloned()
    };
    let leads = !one.address.is_empty();
    let wanted = list(if leads { &one.address } else { before });
    now != before
        && (leads && spot(now) == spot(&one.address)
            || (many(&one.kind) || !leads) && wanted.is_some() && list(now) == wanted)
}

/// (name, who, kind) as the name of a link or a button tells it.
pub fn told(text: &str) -> (String, String, String) {
    let text = AGE.sub("", text).squash();
    let parts: Vec<&str> = text.split('·').map(|part| part.bare()).collect();
    for (n, part) in parts.iter().enumerate().skip(1) {
        // "Parsley · Song · Ada Finch"
        if let Some(kind) = find_in(SORTS, part) {
            return (
                parts[..n].join(" · "),
                parts[n + 1..].join(", "),
                kind.into(),
            );
        }
    }
    let (mut name, mut who) = (text.clone(), String::new());
    // "NAME 4 minutes, 22 seconds WHO"
    if let Some((start, end)) = SPAN.iter(&text).last().map(|m| (m.start(), m.end())) {
        name = text[..start].rstrip(" -–·,").to_owned();
        who = text[end..].bare().to_owned();
    }
    let name = re!("^(?:view|see|show) details (?:for|of) ", "i").sub("", &name);
    (
        name,
        if who.size() < 60 { who } else { String::new() },
        String::new(),
    )
}

fn middle(rect: Rect) -> (f64, f64) {
    (
        f64::from(rect[0]) + f64::from(rect[2]) / 2.0,
        f64::from(rect[1]) + f64::from(rect[3]) / 2.0,
    )
}

fn apart(a: Rect, b: Rect) -> f64 {
    let ((ax, ay), (bx, by)) = (middle(a), middle(b));
    (ax - bx).abs() + (ay - by).abs()
}

/// Something that can be played.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    pub title: String,
    pub by: String,
    pub kind: String,
    /// The place to press.
    pub rect: Rect,
    /// It has a play button of its own.
    pub button: bool,
    pub address: String,
    /// What the button is called.
    pub name: String,
}

#[derive(Clone, Default)]
struct One {
    at: usize,
    names: Vec<String>,
    links: Vec<Rect>,
    piece: Piece,
}

/// A list of many, and no single one.
pub fn many(kind: &str) -> bool {
    MANY.contains(&kind)
}

/// What can be played, in the order in which the page is read.
pub fn items(rows: &[Row], area: Area) -> Vec<Piece> {
    let [left, top, right, bottom] = area;
    let window = [left, top, right - left, bottom - top];
    let seen: Vec<(usize, &Row)> = rows
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.title.bare().is_empty() && e.enabled && inside(e.rect, window))
        .collect();
    let links: Vec<(usize, &Row, &str)> = seen
        .iter()
        .filter(|(_, e)| e.kind == LINK && !e.value().is_empty())
        .map(|&(n, e)| (n, e, sort(e.value())))
        .collect();
    let mut makers = vec![];
    let mut spots: Vec<(Vec<String>, One)> = vec![];
    for &(n, e, kind) in &links {
        if kind == "artist" {
            makers.push((n, e));
        } else if !["", "ad"].contains(&kind) {
            let (name, who, told) = told(&e.title);
            if told == "artist" {
                continue;
            }
            let key = spot(e.value());
            if !spots.iter().any(|(k, _)| *k == key) {
                let piece = Piece {
                    by: who,
                    kind: if told.is_empty() { kind.into() } else { told },
                    address: e.value().into(),
                    ..Piece::default()
                };
                spots.push((
                    key.clone(),
                    One {
                        at: n,
                        piece,
                        ..One::default()
                    },
                ));
            }
            if let Some((_, one)) = spots.iter_mut().find(|(k, _)| *k == key) {
                one.names.push(name);
                one.links.push(e.rect);
            }
        }
    }
    let mut found: Vec<One> = spots
        .into_iter()
        .map(|(_, one)| one)
        .filter(|one| one.names.iter().any(|name| !name.is_empty()))
        .collect();
    for one in &mut found {
        // "Play NAME Action menu" and "NAME": the shortest that all others hold. A picture tells only how long it is
        let named: Vec<&String> = one.names.iter().filter(|name| !name.is_empty()).collect();
        let short = named
            .iter()
            .filter(|name| named.iter().all(|other| other.contains(name.as_str())))
            .min_by_key(|name| name.size())
            .unwrap_or(&named[0]);
        one.piece.title = (*short).clone();
        one.piece.rect = one.links[one
            .names
            .iter()
            .position(|name| *name == one.piece.title)
            .unwrap_or(0)];
    }
    let buttons: Vec<(usize, &Row)> = seen
        .iter()
        .filter(|(_, e)| e.kind == BUTTON)
        .copied()
        .collect();
    let nearest = |rect: Rect, one: &One| {
        one.links
            .iter()
            .map(|link| apart(rect, *link))
            .fold(f64::INFINITY, f64::min)
    };
    for &(n, e) in &buttons {
        let title = e.title.squash();
        let Some(m) = re!("Play (.+)").full(&title).filter(|m| !CONTROL.is(&m[1])) else {
            continue;
        };
        let (name, who, _) = told(&m[1]);
        let mut near: Option<(f64, usize)> = None;
        for (k, one) in found.iter().enumerate() {
            let own = &one.piece.title;
            let far = nearest(e.rect, one);
            if !one.piece.button
                && (name == *own || name.starts_with(&format!("{own} ")))
                && far < 420.0
                && near.is_none_or(|(best, _)| far < best)
            {
                near = Some((far, k));
            }
        }
        if let Some((_, k)) = near {
            let one = &mut found[k];
            if one.piece.by.is_empty() {
                one.piece.by = re!(r"^(?:[-–·]|by\b)\s*", "i")
                    .sub("", name.tail(one.piece.title.size() as isize).bare());
            }
            one.piece.rect = e.rect;
            one.piece.button = true;
            one.piece.name = e.title.clone();
            one.at = one.at.min(n);
        } else {
            found.push(One {
                at: n,
                links: vec![e.rect],
                names: vec![],
                piece: Piece {
                    title: name,
                    by: who,
                    rect: e.rect,
                    button: true,
                    name: e.title.clone(),
                    ..Piece::default()
                },
            });
        }
    }
    let others: Vec<&Row> = links
        .iter()
        .filter(|(_, _, kind)| kind.is_empty())
        .map(|(_, link, _)| *link)
        .collect();
    for &(n, e) in &buttons {
        if !re!("play(?: button)?", "i").is(e.title.bare()) {
            continue;
        }
        if let Some(k) = beside(e.rect, &found) {
            let one = &mut found[k];
            one.piece.rect = e.rect;
            one.piece.button = true;
            one.at = one.at.min(n);
        } else if let Some((link, by)) = unknown(e.rect, &others) {
            found.push(One {
                at: n,
                links: vec![link.rect],
                names: vec![],
                piece: Piece {
                    title: link.title.squash(),
                    by,
                    kind: "song".into(),
                    rect: e.rect,
                    button: true,
                    address: link.value().into(),
                    name: String::new(),
                },
            });
        }
    }
    // The album is named behind a song of it. That is no second thing to play.
    let pieces: Vec<One> = found
        .iter()
        .filter(|one| !many(&one.piece.kind))
        .cloned()
        .collect();
    let level = |a: &One, b: &One| {
        a.links.iter().any(|x| {
            b.links
                .iter()
                .any(|y| (middle(*x).1 - middle(*y).1).abs() < 40.0)
        })
    };
    found.retain(|one| {
        !many(&one.piece.kind)
            || one.piece.button
            || !pieces
                .iter()
                .any(|piece| piece.at < one.at && level(piece, one))
    });
    found.sort_by_key(|one| one.at);
    for k in 0..found.len() {
        let end = found.get(k + 1).map_or(1_000_000_000, |after| after.at);
        let one = &mut found[k];
        let who: Vec<String> = makers
            .iter()
            .filter(|(n, e)| {
                let far = one
                    .links
                    .iter()
                    .map(|rect| (middle(e.rect).1 - middle(*rect).1).abs())
                    .fold(f64::INFINITY, f64::min);
                one.at < *n && *n < end && !e.title.starts_with("Go to ") && far < 130.0
            })
            .map(|(_, e)| e.title.bare().to_owned())
            .collect();
        if !who.is_empty() && (one.piece.by.is_empty() || who.contains(&one.piece.by)) {
            one.piece.by = unique(who).join(", ");
        }
    }
    found.into_iter().map(|one| one.piece).collect()
}

/// What a button that only says "Play" belongs to: the picture it lies on, or the name to its right.
fn beside(rect: Rect, found: &[One]) -> Option<usize> {
    let [x, y, w, h] = rect.map(i64::from);
    let links: Vec<(usize, [i64; 4])> = found
        .iter()
        .enumerate()
        .filter(|(_, one)| !one.piece.button)
        .flat_map(|(n, one)| one.links.iter().map(move |link| (n, link.map(i64::from))))
        .collect();
    let shared = |l: &[i64; 4]| {
        ((x + w).min(l[0] + l[2]) - x.max(l[0])).max(0)
            * ((y + h).min(l[1] + l[3]) - y.max(l[1])).max(0)
    };
    let under = links
        .iter()
        .filter(|(_, l)| shared(l) as f64 > (w * h) as f64 / 4.0)
        .map(|(n, l)| (l[2] * l[3], *n))
        .min();
    let right = links
        .iter()
        .filter(|(_, l)| {
            let line = l[1] as f64 + l[3] as f64 / 2.0;
            (-5..60).contains(&(l[0] - x - w)) && (y as f64) < line && line < (y + h) as f64
        })
        .map(|(n, l)| (l[0] - x - w, *n))
        .min();
    let below = links
        .iter()
        .filter(|(_, l)| (-5..40).contains(&(l[1] - y - h)) && (l[0] - x).abs() < 12)
        .map(|(n, l)| (l[1] - y - h, *n))
        .min();
    under.or(right).or(below).map(|(_, n)| n)
}

/// The title beside a "Play" on a site whose addresses do not tell what they lead to, and who made it: that address is the
/// beginning of the other one.
fn unknown<'a>(rect: Rect, links: &[&'a Row]) -> Option<(&'a Row, String)> {
    let [x, y, w, h] = rect;
    let near: Vec<&Row> = links
        .iter()
        .copied()
        .filter(|link| {
            let line = middle(link.rect).1;
            (-5..60).contains(&(link.rect[0] - x - w))
                && f64::from(y - 5) < line
                && line < f64::from(y + h + 5)
        })
        .collect();
    let deep = |link: &Row| {
        Url::split(link.value())
            .unwrap_or_default()
            .path
            .rstrip("/")
            .split('/')
            .count()
    };
    // The first of the deepest ones.
    let one = near.iter().copied().rev().max_by_key(|link| deep(link))?;
    if one.value().rstrip("/").matches('/').count() < 4 {
        return None; // "https://site/name" is a person or a part of the site
    }
    let by = near.iter().find(|link| {
        !std::ptr::eq(**link, one)
            && one
                .value()
                .starts_with(&format!("{}/", link.value().rstrip("/")))
    });
    Some((
        one,
        by.map_or(String::new(), |link| link.title.bare().into()),
    ))
}

/// The words of a name, however it is written: no accents, no signs, numbers as digits.
pub fn plain(text: &str) -> Vec<String> {
    let text: String = normal::nfkd(&numerals(text).replace('&', " and "))
        .chars()
        .filter(|c| !combining(*c))
        .collect();
    let text = re!(r"[\W_]+").sub(" ", &re!("['’]").sub("", &text.casefold()));
    text.words()
        .into_iter()
        .map(|word| {
            SMALL
                .iter()
                .find(|(one, _)| *one == word)
                .map_or(word, |(_, digit)| digit)
                .to_owned()
        })
        .collect()
}

/// What a title can be called, and how much that counts: as it is, without brackets, a part of "WHO - NAME (Lyric) ft. WHO".
fn names(title: &str) -> Vec<(String, f64)> {
    let short = |text: &str| WITH.sub("", &BRACKETS.sub("", text));
    let mut out = vec![(title.to_owned(), 4.0), (short(title), 3.9)];
    for part in re!(r"\s+[-–—|•·:~/]+\s+|\s*[|•]\s*|:\s+").split(title) {
        out.push((part.to_owned(), 3.8));
        out.push((short(part), 3.8));
    }
    out
}

fn ratio(a: &str, b: &str) -> f64 {
    difflib::Matcher::exact(a, b).ratio()
}

/// Two spellings of what sounds the same: "him" and "Hymn", "Silber" and "Silver". Not "Rain" and "Train".
fn heard(said: &[String], name: &[String]) -> bool {
    let coarse = |word: &str| bones(word).replace('F', "P");
    let same = |a: &String, b: &String| {
        a == b
            || sound(a) == sound(b)
            || a.size().min(b.size()) > 4 && coarse(a) == coarse(b) && ratio(a, b) >= 0.6
    };
    let (a, b) = (said.concat(), name.concat());
    if said.len() == name.len() {
        return said.iter().zip(name).all(|(a, b)| same(a, b))
            || said.len() > 1
                && b.size() > 8
                && said.iter().zip(name).all(|(a, b)| coarse(a) == coarse(b))
                && ratio(&sounds(&a), &sounds(&b)) >= 0.8;
    }
    a.size().min(b.size()) > 5
        && (sound(&a) == sound(&b) || coarse(&a) == coarse(&b) && ratio(&a, &b) >= 0.8)
}

/// How well a name fits, from 0 to 4. From 3 on it is clear without any pointing.
pub fn level(said: &str, title: &str, here: bool) -> f64 {
    let want = plain(said);
    let mut best: f64 = 0.0;
    if want.is_empty() {
        return best;
    }
    for (name, worth) in names(title) {
        let have = plain(&name);
        if have.is_empty() {
            continue;
        }
        if want == have {
            best = best.max(worth);
        } else if heard(&want, &have) {
            best = best.max(worth - 0.5);
        } else if have.starts_with(&want) {
            best = best.max(if want.len() > 1 && want.concat().size() > 7 {
                3.1
            } else {
                2.0
            });
        } else if here {
            let text = format!(" {} ", have.join(" "));
            if text.contains(&format!(" {} ", want.join(" "))) {
                best = best.max(1.9);
            } else if want.iter().all(|word| text.contains(&format!(" {word} "))) {
                best = best.max(1.8);
            } else {
                let near = alike(&want.join(" "), &have.join(" "), false);
                if near >= 0.84 && have.len() < want.len() + 3 {
                    best = best.max(near);
                }
            }
        }
    }
    best
}

/// Whether somebody is told to be the artist, or is named in the title.
fn sings(who: &str, one: &Piece, title: bool) -> bool {
    let want = plain(who);
    let artist = re!(r",\s*|\s+&\s+|\s+and\s+")
        .split(&one.by)
        .into_iter()
        .map(plain)
        .any(|have| !have.is_empty() && (want == have || heard(&want, &have)));
    artist
        || title
            && format!(" {} ", plain(&one.title).join(" "))
                .contains(&format!(" {} ", want.join(" ")))
}

/// Whether the name is that of the artist: it stands in front of several titles, "WHO - ONE" and "WHO - OTHER".
fn artist(said: &str, chosen: &[&Piece]) -> bool {
    let parts: Vec<Vec<String>> = chosen
        .iter()
        .map(|one| {
            re!(r"\s+[-–—|:]+\s+|:\s+")
                .split_some(&one.title, 1)
                .into_iter()
                .map(|part| plain(&WITH.sub("", &BRACKETS.sub("", part))).join(" "))
                .collect()
        })
        .collect();
    let said = plain(said).join(" ");
    chosen.len() > 1
        && parts.iter().all(|part| part.len() == 2 && part[0] == said)
        && unique(parts.iter().map(|part| part[1].clone())).len() == parts.len()
}

/// (name, who) for every way to read it: "Stand by Me" is a name, "Silver Lines by Tara Quill" is both.
fn ways(title: &str) -> Vec<(String, String)> {
    let mut out = vec![(title.to_owned(), String::new())];
    out.extend(
        re!(r"\s+(?:by|from)\s+", "i")
            .iter(title)
            .map(|m| (m.before().to_owned(), m.after().to_owned())),
    );
    if let Some(m) = re!(r"(.+?)\s+(?:song|track|video|music|playlist|album)", "i").full(title) {
        out.push((m[1].into(), String::new()));
    }
    out
}

/// Only what was asked for: a song is one piece, a playlist holds many. On a page without songs a video is one.
fn of<'a>(found: &[&'a Piece], kind: &str) -> Vec<&'a Piece> {
    let some = |check: &dyn Fn(&Piece) -> bool| {
        found
            .iter()
            .copied()
            .filter(|one| check(one))
            .collect::<Vec<_>>()
    };
    if many(kind) {
        return some(&|one| one.kind == kind);
    }
    let pieces = some(&|one| !many(&one.kind));
    match kind {
        "video" | "movie" | "episode" => {
            let own: Vec<_> = pieces
                .iter()
                .copied()
                .filter(|one| one.kind == kind)
                .collect();
            if own.is_empty() { pieces } else { own }
        }
        "" => found.to_vec(),
        _ => pieces,
    }
}

/// The list that is the page itself: the title of the page names it, or it alone has a button and no address to go to.
pub fn own<'a>(found: &'a [Piece], page: &str) -> Option<&'a Piece> {
    let heads: Vec<Vec<String>> = if page.is_empty() {
        vec![]
    } else {
        names(page).iter().map(|(part, _)| plain(part)).collect()
    };
    let named = found.iter().find(|one| {
        one.button && (one.kind.is_empty() || many(&one.kind)) && heads.contains(&plain(&one.title))
    });
    named.or_else(|| {
        let bare: Vec<&Piece> = found
            .iter()
            .filter(|one| one.button && one.kind.is_empty())
            .collect();
        if bare.len() == 1 && found.len() > 2 {
            Some(bare[0])
        } else {
            None
        }
    })
}

/// The ones that are meant: none, one, or several that fit as well. `page`: the title of the page, which names the list on it.
pub fn find(found: &[Piece], wish: &Wish, page: &str) -> Vec<Piece> {
    let whole = own(found, page);
    let every: Vec<&Piece> = found.iter().collect();
    let line: Vec<&Piece> = found
        .iter()
        .filter(|one| !whole.is_some_and(|whole| std::ptr::eq(whole, *one)))
        .collect();
    let out = |some: Vec<&Piece>| some.into_iter().cloned().collect::<Vec<Piece>>();
    let first = |some: Vec<&Piece>| {
        some.first()
            .map(|one| (*one).clone())
            .into_iter()
            .collect::<Vec<Piece>>()
    };
    if wish.nth != 0 {
        let line = of(&line, &wish.kind);
        let far = wish.nth.unsigned_abs() as usize;
        if line.len() < far {
            return vec![];
        }
        return vec![
            line[if wish.nth > 0 {
                far - 1
            } else {
                line.len() - far
            }]
            .clone(),
        ];
    }
    let kind = if wish.kind.is_empty() {
        "song"
    } else {
        &wish.kind
    };
    if wish.title.is_empty() {
        if wish.some {
            let some = of(&line, kind);
            return first(if some.is_empty() { every } else { some });
        }
        if let Some(whole) = whole.filter(|_| wish.kind.is_empty() || many(&wish.kind)) {
            return vec![whole.clone()];
        }
        return out(of(&every, &wish.kind));
    }
    let singers: Vec<String> = found
        .iter()
        .flat_map(|one| one.by.split(", ").map(|who| plain(who).join(" ")))
        .filter(|who| !who.is_empty())
        .collect();
    let (mut best, mut chosen): (f64, Vec<&Piece>) = (0.0, vec![]);
    for one in found {
        let mut fits: f64 = 0.0;
        for (name, who) in ways(&wish.title) {
            if !who.is_empty() && !sings(&who, one, true) {
                continue;
            }
            if singers.contains(&plain(&name).join(" ")) && plain(&name) != plain(&one.title) {
                continue; // it is somebody's name, also where it stands in a title
            }
            fits = fits.max(level(&name, &one.title, wish.here));
        }
        if fits > best + 0.01 {
            (best, chosen) = (fits, vec![]);
        }
        if fits > 0.0 && (fits - best).abs() <= 0.01 {
            chosen.push(one);
        }
    }
    if best < if wish.here { 0.1 } else { 3.0 } {
        let theirs: Vec<&Piece> = found
            .iter()
            .filter(|one| sings(&wish.title, one, false))
            .collect();
        let some = of(&theirs, kind);
        return first(if some.is_empty() { theirs } else { some });
    }
    if many(&wish.kind) {
        let some = of(&chosen, &wish.kind);
        chosen = if some.is_empty() { chosen } else { some };
    } else if chosen.iter().any(|one| !many(&one.kind)) {
        chosen = of(&chosen, kind);
    }
    if artist(&wish.title, &chosen) {
        return first(chosen);
    }
    let mut last: Vec<((String, String), &Piece)> = vec![];
    for one in chosen.into_iter().rev() {
        let key = (plain(&one.title).join(" "), one.by.clone());
        match last.iter_mut().find(|(k, _)| *k == key) {
            Some(same) => same.1 = one,
            None => last.push((key, one)),
        }
    }
    out(last.into_iter().rev().map(|(_, one)| one).collect())
}

/// (what was asked for, the answer, "yes", "no" or "") after "Shall I search for it?", else None.
pub fn answered(text: &str) -> Option<(Wish, String, &'static str)> {
    let (first, _, rest) = text.partition("\nYou asked: ");
    let (question, found, answer) = rest.partition("\nThe user answered: ");
    if found.is_empty() {
        return None;
    }
    let wanted = wish(first).filter(|wanted| question == MISSING.replace("{}", &wanted.title))?;
    Some((
        Wish {
            here: false,
            ..wanted
        },
        answer.bare().into(),
        mind::answers(answer, question),
    ))
}

/// Whether a request can be carried out without asking the model. What "it" is, somebody has to know who heard the words before.
pub fn clear(text: &str, apps: &Apps) -> bool {
    wish(text).is_some_and(|wanted| {
        wanted.here && (!wanted.title.is_empty() || wanted.nth != 0 || !wanted.kind.is_empty())
            || looking(&wanted, "", apps).is_some()
    })
}

fn host(address: &str) -> String {
    Url::split(address)
        .unwrap_or_default()
        .hostname()
        .without_start("www.")
        .into()
}

/// The search for it: on the site that was named, else on the one in front (`address`), else where such things are. None:
/// that is not for a search.
pub fn looking(wish: &Wish, address: &str, apps: &Apps) -> Option<Plan> {
    let search = |site: &str| {
        L::SEARCH
            .iter()
            .find(|(one, _)| *one == site)
            .map_or("", |(_, url)| url)
    };
    let here = host(address);
    let front = SITES
        .iter()
        .map(|(_, name)| *name)
        .find(|name| !here.is_empty() && here == host(search(name)))
        .unwrap_or("");
    let usual = if wish.kind == "video" {
        "youtube"
    } else {
        "youtube music"
    };
    let site = [wish.site.as_str(), front, usual]
        .into_iter()
        .find(|site| !site.is_empty())
        .unwrap_or(usual);
    if wish.here
        || wish.title.is_empty() && !wish.some
        || ["movie", "episode"].contains(&wish.kind.as_str()) && wish.site.is_empty()
        || wish.site.is_empty() && apps.resolve(&wish.title).is_some()
    {
        return None;
    }
    if wish.title.is_empty() {
        return Some(Plan {
            app: "edge".into(),
            url: format!(
                "https://{}/",
                Url::split(search(site)).unwrap_or_default().netloc
            ),
            label: format!("Open {site}"),
            play: "music".into(),
            ..Plan::new("open_site")
        });
    }
    Some(Plan {
        app: "edge".into(),
        url: L::search_url(site, &wish.title).unwrap_or_default(),
        label: format!("Play \"{}\" on {site}", wish.title),
        play: wish.title.clone(),
        ..Plan::new("search")
    })
}

/// Whether the page is the one that was asked for. A site may put the country in front of the path.
pub fn shows(address: &str, url: &str) -> bool {
    let (wanted, now) = (
        Url::split(url).unwrap_or_default(),
        Url::split(address).unwrap_or_default(),
    );
    let (asks, there) = (query_of(&wanted), query_of(&now));
    host(url) == host(address)
        && unquote(&now.path)
            .rstrip("/")
            .ends_with(unquote(&wanted.path).rstrip("/"))
        && asks
            .iter()
            .all(|(name, value)| asked(&there, name) == Some(value))
}

/// One of several that fit as well, for the person to choose by the number on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub title: String,
    pub kind: i32,
    pub rect: Rect,
    pub request: String,
}

/// (the question, what stands to choose)
pub fn several(chosen: &[Piece], found: &[Piece], page: &str) -> (String, Vec<Choice>) {
    let whole = own(found, page);
    let line: Vec<&Piece> = found
        .iter()
        .filter(|one| !whole.is_some_and(|whole| std::ptr::eq(whole, *one)))
        .collect();
    let request = |one: &Piece| match line.iter().position(|other| *other == one) {
        Some(n) => format!("Play number {} on this page", n + 1),
        None => "Play this playlist".into(),
    };
    let same = unique(chosen.iter().map(|one| plain(&one.title).join(" "))).len() == 1;
    let told: Vec<String> = chosen
        .iter()
        .take(4)
        .enumerate()
        .map(|(n, one)| {
            let what = if same && !one.by.is_empty() {
                format!("by {}", one.by)
            } else {
                one.title.head(60).into()
            };
            format!("number {} {what}", n + 1)
        })
        .collect();
    let head = if same {
        format!(
            "I see “{}” {} times",
            chosen[0].title.head(60),
            chosen.len()
        )
    } else {
        "I see several".into()
    };
    let more = if chosen.len() > 4 {
        format!(" and {} more", chosen.len() - 4)
    } else {
        String::new()
    };
    let rows = chosen
        .iter()
        .take(20)
        .map(|one| Choice {
            title: one.title.clone(),
            kind: if one.button { BUTTON } else { LINK },
            rect: one.rect,
            request: request(one),
        })
        .collect();
    (
        format!("{head}: {}{more}. Which one do you mean?", told.join(", ")),
        rows,
    )
}

/// The whole of one rectangle lies in the other, but for a frame of some pixels.
pub fn holds(outer: Rect, inner: Rect) -> bool {
    inner[0] >= outer[0] - 4
        && inner[1] >= outer[1] - 4
        && inner[0] + inner[2] <= outer[0] + outer[2] + 4
        && inner[1] + inner[3] <= outer[1] + outer[3] + 4
}

/// What belongs to it: it holds the point in the middle and most of the rest, for a button may stand out of its line a little.
pub fn around(outer: Rect, inner: Rect) -> bool {
    let [x, y, w, h] = inner;
    let wide = (x + w).min(outer[0] + outer[2]) - x.max(outer[0]);
    let high = (y + h).min(outer[1] + outer[3]) - y.max(outer[1]);
    wide > 0
        && high > 0
        && f64::from(wide) * f64::from(high) >= 0.6 * f64::from(w) * f64::from(h)
        && outer[3] <= 4 * h
}
