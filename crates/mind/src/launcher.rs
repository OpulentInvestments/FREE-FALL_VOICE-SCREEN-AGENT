//! The apps and websites that can be opened by name. Here is only what a name means; starting them is done elsewhere.

use std::{collections::HashSet, sync::LazyLock};

use xenode_py::{
    Kind, Re, Str, re,
    re::escape,
    url::{Url, quote, quote_plus},
};

/// name -> (executable to launch, process image that owns its windows)
pub const APPS: &[(&str, &[&str])] = &[
    ("edge", &["msedge.exe", "msedge.exe"]),
    ("microsoft edge", &["msedge.exe", "msedge.exe"]),
    ("browser", &["msedge.exe", "msedge.exe"]),
    ("chrome", &["chrome.exe", "chrome.exe"]),
    ("google chrome", &["chrome.exe", "chrome.exe"]),
    ("firefox", &["firefox.exe", "firefox.exe"]),
    ("notepad", &["notepad.exe", "notepad.exe"]),
    ("calculator", &["calc.exe", "calculatorapp.exe"]),
    ("calc", &["calc.exe", "calculatorapp.exe"]),
    ("file manager", &["explorer.exe", "explorer.exe"]),
    ("file explorer", &["explorer.exe", "explorer.exe"]),
    ("explorer", &["explorer.exe", "explorer.exe"]),
    ("files", &["explorer.exe", "explorer.exe"]),
    ("paint", &["mspaint.exe", "mspaint.exe"]),
    ("wordpad", &["write.exe", "wordpad.exe"]),
    ("snipping tool", &["snippingtool.exe", "snippingtool.exe"]),
    ("word", &["winword.exe", "winword.exe"]),
    ("excel", &["excel.exe", "excel.exe"]),
    ("powerpoint", &["powerpnt.exe", "powerpnt.exe"]),
    ("outlook", &["olk.exe", "olk.exe"]),
    ("vlc", &["vlc.exe", "vlc.exe"]),
    ("spotify", &["spotify.exe", "spotify.exe"]),
    ("vs code", &["code.exe", "code.exe"]),
    ("vscode", &["code.exe", "code.exe"]),
    ("visual studio code", &["code.exe", "code.exe"]),
];

pub const BROWSER_EXES: &[&str] = &[
    "msedge.exe",
    "chrome.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
];

/// Well-known web destinations (always https).
pub const SITES: &[(&str, (&str, &[&str]))] = &[
    (
        "gmail",
        (
            "https://mail.google.com/",
            &["gmail", "sign in", "google accounts", "inbox"],
        ),
    ),
    (
        "google mail",
        (
            "https://mail.google.com/",
            &["gmail", "sign in", "google accounts", "inbox"],
        ),
    ),
    (
        "youtube music",
        ("https://music.youtube.com/", &["youtube music"]),
    ),
    (
        "yt music",
        ("https://music.youtube.com/", &["youtube music"]),
    ),
    (
        "ytmusic",
        ("https://music.youtube.com/", &["youtube music"]),
    ),
    (
        "youtube music website",
        ("https://music.youtube.com/", &["youtube music"]),
    ),
    ("yt", ("https://www.youtube.com/", &["youtube"])),
    ("youtube", ("https://www.youtube.com/", &["youtube"])),
    ("google", ("https://www.google.com/", &["google"])),
    (
        "google drive",
        ("https://drive.google.com/", &["drive", "sign in"]),
    ),
    (
        "google calendar",
        ("https://calendar.google.com/", &["calendar", "sign in"]),
    ),
    ("google maps", ("https://www.google.com/maps", &["maps"])),
    ("maps", ("https://www.google.com/maps", &["maps"])),
    (
        "outlook web",
        ("https://outlook.live.com/", &["outlook", "sign in"]),
    ),
    ("github", ("https://github.com/", &["github"])),
    ("wikipedia", ("https://www.wikipedia.org/", &["wikipedia"])),
    ("bing", ("https://www.bing.com/", &["bing"])),
    ("chatgpt", ("https://chatgpt.com/", &["chatgpt"])),
    ("reddit", ("https://www.reddit.com/", &["reddit"])),
    ("netflix", ("https://www.netflix.com/", &["netflix"])),
    ("amazon", ("https://www.amazon.com/", &["amazon"])),
    ("whatsapp", ("https://web.whatsapp.com/", &["whatsapp"])),
    ("whatsapp web", ("https://web.whatsapp.com/", &["whatsapp"])),
];

pub const SEARCH: &[(&str, &str)] = &[
    ("google", "https://www.google.com/search?q={}"),
    ("youtube", "https://www.youtube.com/results?search_query={}"),
    ("youtube music", "https://music.youtube.com/search?q={}"),
    ("spotify", "https://open.spotify.com/search/{path}"),
    ("soundcloud", "https://soundcloud.com/search?q={}"),
    ("apple music", "https://music.apple.com/search?term={}"),
    ("bing", "https://www.bing.com/search?q={}"),
    (
        "wikipedia",
        "https://en.wikipedia.org/w/index.php?search={}",
    ),
];

pub static DENY_APPS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(powershell|command prompt|\bcmd\b|terminal|wsl|bash|registry|regedit|group policy|gpedit|task scheduler|services|computer management|disk management|diskpart|credential|password|bitlocker|uac|user account|defender|firewall|security|recovery|reset this pc|format)",
        "i",
    )
});

pub const URL_ALIASES: &[(&str, &str)] = &[
    ("www.youtube.com/music", "music.youtube.com"),
    ("youtube.com/music", "music.youtube.com"),
];

pub const SEARCH_ALIASES: &[(&str, &str)] = &[
    ("yt music", "youtube music"),
    ("ytmusic", "youtube music"),
    ("yt", "youtube"),
];

/// Store/MSIX apps whose process is known: lets "open" switch to an already-running window.
pub const APPID_OWNERS: &[(&str, &str)] = &[("claude", "claude.exe")];

pub const APP_ALIASES: &[(&str, &str)] = &[
    ("claude code", "claude"),
    ("claude desktop", "claude"),
    ("claude app", "claude"),
    ("the claude app", "claude"),
];

/// What Windows has in its Start menu, by small names. It is asked for once and handed in: these rules ask nobody.
#[derive(Clone, Debug, Default)]
pub struct Apps {
    /// (name, AppID) of everything that may be opened
    pub start: Vec<(String, String)>,
    /// Command lines, the registry and the like: only after a yes.
    pub closed: Vec<(String, String)>,
    /// The ones that the user has said yes to.
    pub allowed: HashSet<String>,
}

/// How an app is started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Exe,
    AppId,
}

impl Apps {
    /// `all`: every app of the Start menu, by its small name.
    pub fn new(all: impl IntoIterator<Item = (String, String)>) -> Apps {
        let (closed, start) = all.into_iter().partition(|(name, _)| DENY_APPS.has(name));
        Apps {
            start,
            closed,
            allowed: HashSet::new(),
        }
    }

    pub fn id(&self, name: &str) -> Option<&str> {
        self.start
            .iter()
            .find(|(one, _)| one == name)
            .map(|(_, id)| id.as_str())
    }

    /// What such a program is called in the Start menu, "" when there is none like that.
    pub fn closed_app(&self, name: &str) -> String {
        let n = normalize(name);
        let n = match n.as_str() {
            "cmd" | "command line" => "command prompt",
            "power shell" => "powershell",
            n => n,
        };
        if self.closed.iter().any(|(one, _)| one == n) {
            return n.into();
        }
        if n.size() <= 2 {
            return String::new();
        }
        let word = Re::of(&format!(r"\b{}\b", escape(n)), "");
        let fits = self
            .closed
            .iter()
            .map(|(one, _)| one)
            .filter(|one| word.has(one));
        fits.min_by_key(|one| one.size())
            .cloned()
            .unwrap_or_default()
    }

    /// The user has said yes to it. That lasts until the app is closed.
    pub fn allow(&mut self, name: &str) {
        let found = self.closed_app(name);
        if !found.is_empty() {
            self.allowed.insert(found);
        }
    }

    pub fn is_allowed(&self, name: &str) -> bool {
        self.allowed.contains(&self.closed_app(name))
    }

    /// (how, launch target, owning program), None when it is not allowed or not known.
    pub fn resolve(&self, name: &str) -> Option<(Way, String, String)> {
        let mut n = normalize(name);
        if n.is_empty() {
            return None;
        }
        if DENY_APPS.has(&n) || n == "cmd" || n == "power shell" {
            let closed = self.closed_app(name);
            if self.allowed.contains(&closed) {
                let id = self
                    .closed
                    .iter()
                    .find(|(one, _)| *one == closed)?
                    .1
                    .clone();
                return Some((Way::AppId, id, String::new()));
            }
        }
        if DENY_APPS.has(&n) {
            return None;
        }
        let alias = |n: &str| find(APP_ALIASES, n).map_or(n.to_owned(), str::to_owned);
        n = alias(&n);
        if let Some(short) = n.strip_suffix(" app").filter(|short| !short.is_empty())
            && app(&n).is_none()
            && self.id(&n).is_none()
        {
            n = alias(short);
        }
        if let Some((exe, owner)) = app(&n) {
            return Some((Way::Exe, exe.into(), owner.into()));
        }
        let id = self.id(&n)?;
        Some((
            Way::AppId,
            id.into(),
            find(APPID_OWNERS, &n).unwrap_or("").into(),
        ))
    }
}

fn find(table: &[(&'static str, &'static str)], name: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(one, _)| *one == name)
        .map(|(_, to)| *to)
}

/// (program, owning program) of an app that is known by itself.
pub fn app(name: &str) -> Option<(&'static str, &'static str)> {
    APPS.iter()
        .find(|(one, _)| *one == name)
        .map(|(_, app)| (app[0], app[1]))
}

/// (address, words of its title)
pub type Site = (String, Vec<String>);

/// (address, words of its title) of a site that is known by name.
pub fn site(name: &str) -> Option<Site> {
    SITES
        .iter()
        .find(|(one, _)| *one == name)
        .map(|(_, (url, words))| ((*url).into(), words.iter().map(|w| (*w).into()).collect()))
}

pub fn normalize(name: &str) -> String {
    let name = name.bare().strip("\"'").low();
    let name = re!(r"^(the|my|a|an)\s+").sub("", &name);
    let name = re!(r"\s+(app|application|program|website|web ?site|site|page)$").sub("", &name);
    re!(r"\s+").sub(" ", &name).strip(" .!").into()
}

/// A URL that is just a catalogued site's home page -> that site (so its title check applies).
fn known_site(raw: &str) -> Option<Site> {
    let m = re!(
        r"(?:https?://)?([a-z0-9.-]+\.[a-z]{2,24})(/[a-z0-9/_-]*)?/?",
        "i"
    )
    .full(raw.bare())?;
    let place = m[1].low() + &m[2].rstrip("/").low();
    let place = find(URL_ALIASES, &place).map_or(place, str::to_owned);
    let (url, words) = SITES.iter().map(|(_, site)| site).find(|(url, _)| {
        let home = url
            .split_once("://")
            .map_or(*url, |(_, home)| home)
            .rstrip("/")
            .low();
        place == home || format!("www.{place}") == home || place == format!("www.{home}")
    })?;
    Some(((*url).into(), words.iter().map(|w| (*w).into()).collect()))
}

/// A site name, a bare domain or an https URL -> (https url, title keywords).
pub fn resolve_url(text: &str) -> Option<Site> {
    if let Some(site) = site(&normalize(text)) {
        return Some(site);
    }
    let raw = text.bare().strip("\"'");
    if let Some(site) = known_site(raw) {
        return Some(site);
    }
    let url = if re!("^https://", "i").starts(raw) {
        raw.to_owned()
    } else if re!("^http://", "i").starts(raw)
        || re!(r#"(?:[a-z0-9-]+\.)+[a-z]{2,24}(?:/[^\s"<>\\]*)?"#, "i").is(raw)
    {
        format!(
            "https://{}",
            if re!("^http://", "i").starts(raw) {
                raw.tail(7)
            } else {
                raw
            }
        )
    } else {
        return None;
    };
    valid_https(&url).then_some((url, vec![]))
}

pub fn valid_https(url: &str) -> bool {
    let Some(u) = Url::split(url) else {
        return false;
    };
    let host = u.hostname();
    u.scheme == "https"
        && !host.is_empty()
        && !u.has_user()
        && !re!(r#"[\s"<>\\^`{|}]"#).has(url)
        && url.is_printable()
        && url.size() <= 2000
        // Never navigate to local or intranet hosts: the assistant must not reach local services.
        && host != "localhost"
        && !host.ends_with(".local")
        && !re!(r"[\d.]+|\[[0-9a-f:]+\]").is(&host)
}

/// The address of the results for these words, None when that search engine is not known.
pub fn search_url(engine: &str, query: &str) -> Option<String> {
    let e = normalize(engine);
    let e = find(SEARCH_ALIASES, &e).unwrap_or(&e);
    let query = query.bare();
    let form = find(SEARCH, e).filter(|_| !query.is_empty())?;
    Some(
        form.replace("{path}", &quote(query, ""))
            .replace("{}", &quote_plus(query)),
    )
}
