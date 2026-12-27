//! Explicit requests that need no visual reasoning: what they come to, as a plan. Carrying it out is done elsewhere.

use std::sync::LazyLock;

use xenode_py::{Kind, Re, Str, re, re::escape};

use crate::{
    browser_actions,
    launcher::{self as L, Apps},
    onpage,
};

pub const OPEN: &str =
    "(?:open|launch|start|run|go to|goto|navigate to|bring up|show me|show|visit|load|pull up)";

pub const IN: &str = "(?:in|on|with|using|via|inside)";

/// Spoken lead-ins ("okay, can you just go to google.com") never change what is asked.
pub static POLITE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^(?:(?:please|can you|could you|would you|will you|just|now|so|well|fine|alright|all right|go ahead and|i want you to|i need you to|let's|hey|hi|hello|ok|okay|freefall|free fall)[\s,.!]+)+",
        "i",
    )
});

pub const CALC_QUESTION: &str = "Which two numbers and operation should I calculate?";

pub const NUMBER: &str =
    r"(-?[0-9]{1,3}(?:,[0-9]{3})+(?:\.[0-9]{1,6})?|-?[0-9]{1,9}(?:\.[0-9]{1,6})?)";

pub const SIGNS: &[(&str, &str)] = &[
    ("+", "+"),
    ("plus", "+"),
    ("-", "-"),
    ("−", "-"),
    ("–", "-"),
    ("minus", "-"),
    ("*", "*"),
    ("x", "*"),
    ("×", "*"),
    ("times", "*"),
    ("multiplied by", "*"),
    ("into", "*"),
    ("/", "/"),
    ("÷", "/"),
    ("divided by", "/"),
];

pub static SUM: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:open (?:the )?calculator (?:and|to) |use (?:the )?calculator to )?(?:calculate|compute|evaluate|work out)\s+(?:(?:what|how much) is )?(-?[0-9]{1,3}(?:,[0-9]{3})+(?:\.[0-9]{1,6})?|-?[0-9]{1,9}(?:\.[0-9]{1,6})?)\s*(multiplied\ by|divided\ by|minus|times|plus|into|\+|\-|−|–|\*|x|×|/|÷)\s*(-?[0-9]{1,3}(?:,[0-9]{3})+(?:\.[0-9]{1,6})?|-?[0-9]{1,9}(?:\.[0-9]{1,6})?)(?: (?:in|on|with|using) (?:the )?calculator)?(?:,? and (?:show|tell|give) me the (?:result|answer)|,? and show the (?:result|answer))?",
        "i",
    )
});

pub const CALC_REQUEST: &str =
    "(?:open calculator and )?(?:calculate|compute|evaluate)(?: in calculator)?";

pub const SEARCH_REQUEST: &str = r"search (?:on )?(google|youtube|youtube\ music|spotify|soundcloud|apple\ music|bing|wikipedia)(?: for)?";

pub const REASONS: &[&[&str]] = &[
    &["esc", r"\besc\b"],
    &["user_input", "you took over"],
    &["panel", "from the panel|panel closed"],
    &["scan_incomplete", "scan was incomplete"],
    &["screen_changing", "screen changed three times"],
    &["app_not_allowed", "not an allowed app"],
    &[
        "foreground_changed",
        "window in front changed|changed to|target changed|lost focus",
    ],
    &[
        "window_not_front",
        "not in front|did not come to the front|come to the front|in front",
    ],
    &[
        "not_installed",
        "not installed|not found|could not find|no installed",
    ],
    &["launch_failed", "could not (?:open|start|launch)"],
    &[
        "page_unconfirmed",
        "never confirmed|did not confirm|cannot confirm its address",
    ],
    &["page_empty", "no readable content"],
    &[
        "scroll_unchanged",
        "scroll position did not change|did not move",
    ],
    &["scroll_unconfirmed", "verify scrolling"],
    &["protected", "protected|secure|credential|password"],
    &["no_window", "no window appeared"],
    &[
        "unconfirmed",
        "could not (?:independently )?confirm|could not verify",
    ],
];

/// A second command behind what is searched for: "... and play the first one", "... , then read it", "... . Note it".
pub static ALSO: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?i)\bthen\b|(?:[.;!?,]\s+|\band\s+)(?:also\s+|please\s+)?(?:go|navigate|switch|scroll|delete|remove|click|press|choose|pick|select|open|launch|start|close|play|watch|pause|stop|read|tell|say|show|give|explain|summari[sz]e|translate|compare|check|sort|filter|find|search|note|write|type|add|put|copy|save|take|make|create|prepare|draft|send|share|print|download|buy|order|book)\s+\S",
        "",
    )
});

/// Sites a person keeps one tab of. WhatsApp even refuses to run in two.
/// several sites at one address: an open tab there may be a map or an old search
pub const SHARED: &[&str] = &["www.google.com"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// "open_site", "open_app", "switch", "new_tab", "app_type", "search" ...
    pub kind: String,
    pub app: String,
    pub url: String,
    pub keywords: Vec<String>,
    pub text: String,
    pub label: String,
    pub steps: Vec<String>,
    /// Left for the planner after this plan ran, such as clicking play on a result.
    pub then: String,
    /// A query whose top search result is clicked and verified after this plan ran.
    pub play: String,
}

impl Plan {
    pub fn new(kind: &str) -> Plan {
        Plan {
            kind: kind.into(),
            ..Plan::default()
        }
    }

    fn with(kind: &str, app: &str, text: &str, label: impl Into<String>) -> Plan {
        Plan {
            app: app.into(),
            text: text.into(),
            label: label.into(),
            ..Plan::new(kind)
        }
    }
}

/// The calculator's display holds the result of a sum such as 348*27.
pub fn shows(title: &str, text: &str) -> bool {
    let Some(sum) = re!(r"(-?[\d.]+)([+*/-])(-?[\d.]+)").full(text) else {
        return false;
    };
    let number = |text: &str| text.parse::<f64>().unwrap_or(f64::NAN);
    let (a, b) = (number(&sum[1]), number(&sum[3]));
    let wanted = match &sum[2] {
        "+" => a + b,
        "-" => a - b,
        "*" => a * b,
        _ => a / b,
    };
    re!(r"Display is ([-−]?[\d,]+(?:\.\d+)?(?:e[+-]\d+)?)", "i")
        .full(title)
        .is_some_and(|found| {
            (number(&found[1].replace(',', "").replace('−', "-")) - wanted).abs()
                <= 1e-9 * wanted.abs().max(1.0)
        })
}

/// A search of the whole web, not of a site or app that was named.
pub fn web_search(plan: Option<&Plan>) -> bool {
    plan.is_some_and(|plan| {
        plan.kind == "search" && plan.steps.iter().any(|step| step == "context_search")
    })
}

pub fn search_question(engine: &str) -> String {
    format!("What should I search for on {}?", engine.title())
}

/// Drops one closing "please" or "thanks". "Play Please Please Please" keeps its title.
pub fn polite_tail(text: &str) -> String {
    match re!(r"(.+?)(?:,\s*|\s+)(please|thanks|thank you)\s*[?.!]*", "is").full(text) {
        Some(m)
            if !re!(r"\bplease$", "i").has(&m[1])
                && !text[m[1].len()..].contains(['"', '\''])
                && !text.contains('\n') =>
        {
            m[1].rstrip(" ,").into()
        }
        _ => text.into(),
    }
}

/// A fixed category for logs. Summaries can name apps or pages, so they are never logged.
pub fn reason_code(summary: &str) -> &'static str {
    REASONS
        .iter()
        .find(|reason| Re::of(reason[1], "i").has(summary))
        .map_or("other", |reason| reason[0])
}

pub fn parse(task: &str, apps: &Apps) -> Option<Plan> {
    let mut t = polite_tail(POLITE.sub("", task.bare()).bare().rstrip(".!"));
    if re!(
        r"(?i)^(?:open|launch|start|switch|search|look up|go to|show|find|calculate|compute|play)\b"
    )
    .starts(&t)
        && !re!(r"(?i)\b(?:type|write|enter)\b|https?://").has(&t)
    {
        t = re!(r"^open\s+for\s+", "i").sub("open ", t.rstrip("?").bare());
    }
    static CALCULATE: LazyLock<Re> = LazyLock::new(|| Re::new(CALC_REQUEST, "i"));
    static ANSWERED: LazyLock<Re> = LazyLock::new(|| {
        let question = escape(CALC_QUESTION);
        Re::new(
            &format!(
                "{CALC_REQUEST}\nYou asked: {question}\nThe user answered: ([0-9]{{1,6}} *[+*-] *[0-9]{{1,6}})"
            ),
            "i",
        )
    });
    if CALCULATE.is(&t) {
        return Some(Plan::with(
            "clarify",
            "",
            CALC_QUESTION,
            "Ask for the calculation",
        ));
    }
    if let Some(sum) = ANSWERED.full(&t).map(|m| m[1].to_owned()) {
        t = format!("calculate {sum}");
    }
    static SEARCHES: LazyLock<Re> = LazyLock::new(|| Re::new(SEARCH_REQUEST, "i"));
    let (original, separator, continuation) = t.partition("\nYou asked: ");
    if let Some(search) = SEARCHES.full(original.rstrip("?.! ")) {
        let engine = search[1].low();
        let question = search_question(&engine);
        if separator.is_empty() {
            return Some(Plan::with(
                "clarify",
                "",
                &question,
                format!("Ask for the {engine} search topic"),
            ));
        }
        let (prompt, answered, topic) = continuation.partition("\nThe user answered: ");
        let topic = topic.bare();
        if !answered.is_empty()
            && prompt == question
            && (1..=300).contains(&topic.size())
            && continuation
                .partition("\nThe user answered: ")
                .2
                .is_printable()
            && let Some(url) = L::search_url(&engine, topic)
        {
            return Some(Plan {
                url,
                ..Plan::with("search", "edge", "", format!("Search {engine}"))
            });
        }
    }
    if t.is_empty() || t.size() > 300 || t.contains('\n') {
        return None;
    }
    let t = t.as_str();
    if re!(
        r"\b(?:and then|then|and) (?:go to|navigate|switch|delete|click|send|download|open|launch|close|prepare|draft|summari[sz]e)\b",
        "i"
    )
    .has(t)
    {
        return None;
    }
    if let Some(operations) = browser_actions::intent(t).filter(|all| !all.is_empty()) {
        let label: Vec<String> = operations.iter().map(|(what, ..)| what.title()).collect();
        return Some(Plan::with("browser", "", t, label.join(" · ")));
    }
    let low = t.low();
    if let Some(m) = re!(
        r"save pending edge download ([\w][\w.()-]{0,140}\.(?:zip|txt|csv|pdf|png|jpg|json))",
        "i"
    )
    .full(t)
    {
        return Some(Plan::with(
            "save_pending",
            "edge",
            &m[1],
            "Save named Edge download",
        ));
    }
    if let Some(m) = re!(
        "(?:find|search for) songs? (?:on youtube music )?matching (.+)",
        "i"
    )
    .full(t)
    {
        return Some(Plan {
            url: L::search_url("youtube music", &m[1]).unwrap_or_default(),
            steps: vec!["songs".into()],
            ..Plan::with(
                "search",
                "edge",
                &m[1],
                "Find matching songs on YouTube Music",
            )
        });
    }
    if let Some(m) = re!(
        "send (?:the )?gmail draft to myself with subject (.{1,90})",
        "i"
    )
    .full(t)
    .filter(|m| m[1].is_printable())
    {
        return Some(Plan::with(
            "selfmail",
            "edge",
            &m[1],
            "Review Gmail draft to yourself",
        ));
    }
    if let Some(m) =
        re!("(pause|resume) (?:media |audio )?playback(?: in (?:microsoft )?edge)?").full(&low)
    {
        return Some(Plan::with(
            "transport",
            "edge",
            &m[1],
            format!("{} Edge playback", m[1].title()),
        ));
    }
    if let Some(m) = re!(r"download\s+(?:the\s+file\s+)?(https://\S+)", "i")
        .full(t)
        .filter(|m| L::valid_https(&m[1]))
    {
        return Some(Plan {
            url: m[1].into(),
            ..Plan::with("open_site", "edge", "download", "Open download URL in Edge")
        });
    }
    if let Some(sum) = SUM.full(&low) {
        let sign = SIGNS
            .iter()
            .find(|(word, _)| *word == &sum[2])
            .map_or("", |(_, sign)| sign);
        let (a, b) = (sum[1].replace(',', ""), sum[3].replace(',', ""));
        if sign != "/" || b.parse::<f64>().is_ok_and(|b| b != 0.0) {
            return Some(Plan::with(
                "calculate",
                "calculator",
                &format!("{a}{sign}{b}"),
                "Calculate in Windows Calculator",
            ));
        }
    }
    // "open notepad and type hello world"
    static TYPES: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"{OPEN}\s+(?:a\s+new\s+)?(notepad|wordpad)(?:\s+window)?\s*(?:,|and|then)\s+(?:type|write|enter)\s+(.+)"
            ),
            "i",
        )
    });
    if let Some(m) = TYPES.full(t) {
        let mut text = m[2].bare();
        if text.size() >= 2 && text.first() == text.last() && text.starts_with(['"', '\'']) {
            text = text.cut(1, -1);
        }
        if (1..=500).contains(&text.size()) {
            return Some(Plan::with(
                "app_type",
                &m[1].low(),
                text,
                format!("Open {} and type text", &m[1]),
            ));
        }
    }
    // "search youtube for lofi" / "search for cats on google"
    static SITE_FIRST: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"search\s+(google|youtube music|youtube|bing|wikipedia)\s+for\s+(.+?)(?:\s+{IN}\s+(edge|chrome|firefox))?"
            ),
            "i",
        )
    });
    static SITE_LAST: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?:search|look\s+up)\s+(?:for\s+)?(.+?)\s+on\s+(google|youtube music|youtube|bing|wikipedia)(?:\s+{IN}\s+(edge|chrome|firefox))?"
            ),
            "i",
        )
    });
    for (pattern, site, words) in [(&SITE_FIRST, 1, 2), (&SITE_LAST, 2, 1)] {
        if let Some(m) = pattern.full(t).filter(|m| !ALSO.has(&m[words]))
            && let Some(url) = L::search_url(&m[site], &m[words])
        {
            let app = if m[3].is_empty() {
                "edge".into()
            } else {
                m[3].low()
            };
            return Some(Plan {
                url,
                ..Plan::with("search", &app, "", format!("Search {}", &m[site]))
            });
        }
    }
    if let Some(m) = re!(r"(?:search(?: the web)? for|look up|google)\s+(.+)", "i")
        .full(t)
        .filter(|m| !ALSO.has(&m[1]))
    {
        return Some(Plan {
            url: L::search_url("google", &m[1]).unwrap_or_default(),
            steps: vec!["context_search".into()],
            ..Plan::with("search", "edge", &m[1], "Searching the web")
        });
    }
    // new tab
    static NEW_TAB: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?:open|create|make|add)\s+(?:a\s+)?new\s+(?:browser\s+)?tab(?:\s+{IN}\s+(edge|chrome|firefox|the browser|my browser))?"
            ),
            "i",
        )
    });
    if let Some(m) = NEW_TAB.full(t) {
        let app = if m[1].is_empty() {
            "edge".into()
        } else {
            m[1].low()
        };
        return Some(Plan::with(
            "new_tab",
            &app.replace("the browser", "edge")
                .replace("my browser", "edge"),
            "",
            "New browser tab",
        ));
    }
    // switch to X
    if let Some(m) = re!(
        r"(?:switch|go back|change|return)\s+to\s+(.+)|(?:focus|activate)\s+(.+)",
        "i"
    )
    .full(t)
    {
        let name = if m[1].is_empty() { &m[2] } else { &m[1] }.bare();
        let known = L::app(&L::normalize(name)).is_some() && apps.resolve(name).is_some();
        return known.then(|| {
            Plan::with(
                "switch",
                name,
                "",
                format!("Switch to {}", L::normalize(name)),
            )
        });
    }
    // "play starboy", "open youtube music and play starboy": its search page. What is said to be on the screen is never searched for.
    let wish = onpage::wish(t);
    if wish.is_some() || re!(r"play\b", "i").starts(t) {
        return wish.and_then(|wish| onpage::looking(&wish, "", apps));
    }
    // "open youtube and search for lofi" / "find lofi on yt music [in edge]" -> its search page
    const SITE: &str = r"(?:the\s+)?(youtube music|yt music|ytmusic|youtube|yt)";
    // "in edge", "on the edge browser", or just "... yt music edge"
    static BROWSER: LazyLock<String> = LazyLock::new(|| {
        format!(
            r"(?:\s+(?:{IN}\s+)?(?:the\s+|my\s+)?(?:edge|microsoft edge|browser)(?:\s+browser)?)?"
        )
    });
    static OPEN_AND_FIND: LazyLock<Re> = LazyLock::new(|| {
        let browser = &*BROWSER;
        Re::new(
            &format!(
                r"{OPEN}\s+{SITE}{browser}\s*,?\s+(?:and|then|and then)\s+(search for|search|find)\s+(.+?){browser}"
            ),
            "i",
        )
    });
    static FIND_ON: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(search for|search|find)\s+(.+?)\s+(?:on|in|using)\s+{SITE}{}",
                *BROWSER
            ),
            "i",
        )
    });
    let found = OPEN_AND_FIND.full(t).or_else(|| FIND_ON.full(t)).map(|m| {
        let g = [m[1].to_owned(), m[2].to_owned(), m[3].to_owned()];
        let [a, b, c] = g;
        if ["youtube music", "yt music", "ytmusic", "youtube", "yt"].contains(&a.low().as_str()) {
            (a, b, c)
        } else {
            (c, a, b)
        }
    });
    if let Some((site, verb, query)) = found {
        let query = re!(r"\s+(?:song|track|music|video|album)$", "i").sub("", query.bare());
        if !query.is_empty()
            && !ALSO.has(&query)
            && let Some(url) = L::search_url(&site, &query)
        {
            return Some(Plan {
                url,
                ..Plan::with(
                    "search",
                    "edge",
                    "",
                    format!("{} \"{query}\" on {}", verb.title(), L::normalize(&site)),
                )
            });
        }
    }
    // open X [in Y]
    static OPENS: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"{OPEN}\s+(.+?)(?:\s+{IN}\s+(?:the\s+|my\s+)?(edge|microsoft edge|chrome|google chrome|firefox|browser|a new tab|new tab)(?:\s+browser)?)?"
            ),
            "i",
        )
    });
    let (target, browser) = match OPENS.full(t) {
        Some(m) => (m[1].bare().to_owned(), m[2].low()),
        // a bare site name ("youtube music") means open it
        None if L::site(&L::normalize(t)).is_some() => (t.bare().to_owned(), String::new()),
        None => return None,
    };
    let mut target = re!(r"^(?:the|my)\s+", "i").sub("", &target);
    if re!(
        r"\.(?:pdf|docx?|xlsx?|pptx?|txt|jpg|jpeg|zip|png|csv)$",
        "i"
    )
    .has(&target)
        && !target.starts_with("https://")
    {
        return None;
    }
    if re!(r"\b(and|then|after)\b", "i").has(&target) {
        return None; // multi-step: leave it to the planner
    }
    // Voice transcription sometimes attaches a domain suffix to a spoken site name.
    if target.low().ends_with(".com")
        && target.contains(' ')
        && L::site(&L::normalize(target.head(-4))).is_some()
    {
        target = target.head(-4).into();
    }
    if let Some((url, keywords)) = L::resolve_url(&target) {
        let app = if ["", "browser", "a new tab", "new tab", "microsoft edge"]
            .contains(&browser.as_str())
        {
            "edge".into()
        } else {
            browser.replace("google ", "")
        };
        return Some(Plan {
            url,
            keywords,
            ..Plan::with(
                "open_site",
                &app,
                "",
                format!("Open {}", L::normalize(&target)),
            )
        });
    }
    // Navigation can refer to an in-app destination. Avoid fuzzy Start menu matches here. Explicit launch requests still
    // use the full resolver.
    if re!(r"^(?:go to|goto|navigate to|show|show me)\s", "i").starts(t) {
        let name = L::normalize(&target);
        let name = L::APP_ALIASES
            .iter()
            .find(|(one, _)| *one == name)
            .map_or(name.as_str(), |(_, to)| to);
        L::app(name)?;
    }
    (browser.is_empty() && apps.resolve(&target).is_some()).then(|| {
        Plan::with(
            "open_app",
            &target,
            "",
            format!("Open {}", L::normalize(&target)),
        )
    })
}
