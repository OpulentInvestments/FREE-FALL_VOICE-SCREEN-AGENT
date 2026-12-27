//! Desktop commands that mean the same in every app: what they are, and what a window is called. Carrying them out is
//! done elsewhere.

use std::sync::LazyLock;

use xenode_py::{Re, Str, difflib, number::round_to, re, re::escape, unique};

use crate::{
    launcher::{self as L, Apps},
    router::{self, Plan},
    window::Window,
    withheld::withheld,
};

pub const SKIP_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "Windows.UI.Core.CoreWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
];

/// a document may be called "Freefall ideas"
pub const OWN_EXES: &[&str] = &["python.exe", "pythonw.exe", "freefall.exe"];

/// Spoken names of common executables. Naming only: the actions below are the same for every app.
pub const EXE_NAMES: &[(&str, &[&str])] = &[
    ("msedge.exe", &["microsoft edge", "edge", "browser"]),
    ("chrome.exe", &["google chrome", "chrome", "browser"]),
    ("firefox.exe", &["firefox", "browser"]),
    ("brave.exe", &["brave", "browser"]),
    ("opera.exe", &["opera", "browser"]),
    ("chatgpt.exe", &["chatgpt", "chat gpt"]),
    ("claude.exe", &["claude", "claude code", "claude desktop"]),
    (
        "explorer.exe",
        &["file explorer", "explorer", "files", "folder"],
    ),
    ("notepad.exe", &["notepad"]),
    ("calculatorapp.exe", &["calculator", "calc"]),
    ("code.exe", &["visual studio code", "vs code", "vscode"]),
    ("winword.exe", &["word", "microsoft word"]),
    ("excel.exe", &["excel", "microsoft excel"]),
    ("powerpnt.exe", &["powerpoint"]),
    ("olk.exe", &["outlook"]),
    ("outlook.exe", &["outlook"]),
    ("spotify.exe", &["spotify"]),
    ("discord.exe", &["discord"]),
    ("slack.exe", &["slack"]),
    ("ms-teams.exe", &["teams", "microsoft teams"]),
    ("whatsapp.exe", &["whatsapp"]),
    ("telegram.exe", &["telegram"]),
    ("vlc.exe", &["vlc", "media player"]),
    ("mspaint.exe", &["paint"]),
    ("steam.exe", &["steam"]),
    ("obs64.exe", &["obs", "obs studio"]),
    ("systemsettings.exe", &["settings"]),
    ("windowsterminal.exe", &["terminal", "windows terminal"]),
    ("snippingtool.exe", &["snipping tool"]),
    ("photos.exe", &["photos"]),
    ("wordpad.exe", &["wordpad"]),
    ("acrobat.exe", &["acrobat", "pdf"]),
];

/// What a browser asks before a page is left that is not saved, and the button that leaves it
pub static LEAVE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "leave|verlassen|quitter|salir|abandonar|sair|reload|changes",
        "i",
    )
});

pub static LEAVES: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"(?:leave|verlassen|quitter|salir|abandonar|sair)\b", "i"));

pub const GENERIC: &[&str] = &[
    "browser",
    "folder",
    "files",
    "media player",
    "pdf",
    "settings",
    "code",
];

pub const FILLER: &[&str] = &[
    "the",
    "this",
    "that",
    "these",
    "my",
    "current",
    "active",
    "app",
    "application",
    "window",
    "windows",
    "program",
    "one",
    "thing",
    "please",
    "screen",
    "a",
    "an",
    "of",
    "in",
    "on",
    "it",
    "here",
    "front",
];

pub static CURRENT_WORDS: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"\b(this|current|active|here|front|focused)\b", ""));

pub static LAST_WORDS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "^(it|that|that one|that window|that app|the same one|same window|same app)$",
        "",
    )
});

pub static PREVIOUS_WORDS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(previous|prior|last used|other|before|earlier|back)\b",
        "",
    )
});

pub static CLOSING: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:close|quit|exit|shut|kill|terminate|dismiss|get rid of)\b",
        "i",
    )
});

pub static WHOLE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:windows?|browsers?|apps?|applications?|programs?|everything|all|quit|exit|kill|terminate)\b",
        "i",
    )
});

/// the little button on a tab
pub static SHUTS_ONE: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"(?:close|schließen|fermer|cerrar|chiudi|fechar)\b", "i"));

pub const LAZY_TREES: &[&str] = &["msedge.exe", "chrome.exe", "brave.exe", "firefox.exe"];

pub static LEAD: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^(?:(?:okay|ok|fine|alright|all right|so|well|hey|hi|hello|yes|yeah|freefall|free fall|please|just|now|go ahead and|can you|could you|would you|will you|can u|i want you to|i need you to|i'd like you to|let's|lets)[\s,.!]+)+",
        "i",
    )
});

pub static TRAIL: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:[\s,]+(?:please|for me|now|right now|quickly|real quick))+$",
        "i",
    )
});

pub const VERB: &str = "(?:minimi[sz]e|maximi[sz]e|restore|un-?minimi[sz]e|close|quit|exit|shut|kill|hide|switch|go|focus|bring|show|activate|scroll|page|move|snap|put|send|reopen|new|next|previous|full ?screen|make|return|jump|flip|open|launch|start|play|search|type|create|add|dismiss)";

pub static SPLIT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(r"\s*(?:,\s*)?(?:\band then\b|\bthen\b|\bafter that\b|\band\b|,)\s+(?={VERB}\b)"),
        "i",
    )
});

/// "Full screen" is about the video in front, if there is one.
pub const FILM: &str = "(?:(?:the|this|that|my) )?(?:youtube )?(?:video|movie|film|clip|player|trailer|episode|stream)(?: player)?";

pub static VIDEO: LazyLock<String> = LazyLock::new(|| format!("(?:it|this|that|{FILM})"));

pub const FULL_SCREEN: &str = "(?:the )?full[ -]?screen(?: mode| view)?";

/// After these nobody can hear the user, and somebody else has to help. They are no windows: "shut down the computer".
pub const PC: &str = "(?:(?:the|this|my) )?(?:pc|computer|laptop|notebook|machine|windows|system)";

pub const NET: &str = "(?:(?:the|my) )?(wi-?fi|wlan|wireless|internet|bluetooth)(?: connection)?";

pub const FLIGHT: &str = "(?:the )?(?:airplane|aeroplane|flight|plane) mode";

pub const GONE: &str = "After that I can't hear you until somebody {} again.";

pub static DEAF: LazyLock<Vec<(Re, &str, &str)>> = LazyLock::new(|| {
    vec![
        (
            Re::new(
                "(?:shut ?down|(?:turn|switch|power) (?:off|down))(?: (?:(?:the|this|my) )?(?:pc|computer|laptop|notebook|machine|windows|system))|(?:shut|turn|switch|power) (?:(?:the|this|my) )?(?:pc|computer|laptop|notebook|machine|windows|system) (?:down|off)|shut ?down|power (?:off|down)",
                "",
            ),
            "shut down",
            "Shutting down ends everything. After that I can't hear you until somebody starts the computer again.",
        ),
        (
            Re::new(
                "(?:restart|reboot)(?: (?:(?:the|this|my) )?(?:pc|computer|laptop|notebook|machine|windows|system))?|start (?:(?:the|this|my) )?(?:pc|computer|laptop|notebook|machine|windows|system) again",
                "",
            ),
            "restart",
            "A restart ends everything. After that I can't hear you until somebody signs in again.",
        ),
        (
            Re::new(
                "(?:sign|log)(?: me)? ?(?:out|off)(?: (?:of|from) (?:(?:the|this|my) )?(?:pc|computer|laptop|notebook|machine|windows|system))?",
                "",
            ),
            "sign out",
            "Signing out of Windows closes every app. After that I can't hear you until somebody signs in again.",
        ),
        (
            Re::new(
                "(?:put|send) (?:(?:the|this|my) )?(?:pc|computer|laptop|notebook|machine|windows|system) (?:to|into) (?:sleep|hibernation)|(?:hibernate|suspend)(?: (?:(?:the|this|my) )?(?:pc|computer|laptop|notebook|machine|windows|system))?",
                "",
            ),
            "sleep",
            "After that I can't hear you until somebody wakes the computer up again.",
        ),
        (
            Re::new(
                "lock (?:(?:(?:the|this|my) )?(?:pc|computer|laptop|notebook|machine|windows|system)|(?:the |my )?screen)",
                "",
            ),
            "lock",
            "After that I can't hear you until somebody signs in again.",
        ),
        (
            Re::new(
                "(?:(?:turn|switch) off|disable|deactivate|disconnect(?: from)?) (?:(?:the|my) )?(wi-?fi|wlan|wireless|internet|bluetooth)(?: connection)?|(?:turn|switch) (?:(?:the|my) )?(wi-?fi|wlan|wireless|internet|bluetooth)(?: connection)? off",
                "",
            ),
            "turn off",
            "",
        ),
        (
            Re::new(
                "(?:(?:turn|switch) on|enable|activate) (?:the )?(?:airplane|aeroplane|flight|plane) mode|(?:turn|switch) (?:the )?(?:airplane|aeroplane|flight|plane) mode on|(?:the )?(?:airplane|aeroplane|flight|plane) mode on",
                "",
            ),
            "turn on",
            "Airplane mode cuts the internet that I need to understand you.",
        ),
    ]
});

/// Windows' own pages for what a person needs when the internet, the sound or the picture is gone. No model is asked.
pub const PAGES: &[(&str, &[&str])] = &[
    ("network-wifi", &["Wi-Fi", "wi-?fi|wlan|wireless"]),
    ("bluetooth", &["Bluetooth", "bluetooth"]),
    ("sound", &["sound", "sound|audio|volume"]),
    ("network", &["network", "network|internet"]),
    ("display", &["display", "display|screen|brightness"]),
    ("powersleep", &["power", "power|battery|sleep"]),
    (
        "network-airplanemode",
        &["Airplane mode", "(?:airplane|aeroplane|flight|plane) mode"],
    ),
    (
        "windowsupdate",
        &["Windows Update", "windows updates?|update"],
    ),
];

pub const SWITCHES: &[&str] = &["network-wifi", "bluetooth", "network-airplanemode"];

/// these find their window themselves
pub const NO_WINDOW: &[&str] = &["minimize_all", "settings", "answer"];

pub const ROUTER_KINDS: &[&str] = &["open_app", "open_site", "new_tab", "switch", "search"];

/// “tests” is how “tabs” is heard now and then
pub const TABS: &str = "(?:tabs?|taps?|tests?)";

pub const SHUT: &str = "(?:close|shut|remove|delete|clear|kill)(?: down)?";

pub static KEEPS: LazyLock<Vec<Re>> = LazyLock::new(|| {
    vec![
        Re::new(
            &format!(
                "(?:just )?{SHUT} (?:all |every )?(?:of )?(?:the |my |these )?(?:open |browser |other )*{TABS}(?: open)?,? ?(?:except|but|other than|apart from|besides|without)(?: for)?(?: not)? (?P<keep>.+?)"
            ),
            "i",
        ),
        Re::new(
            &format!(
                "(?:just )?{SHUT} (?:all |every )?(?:of )?(?:the |my )?(?:other|remaining|rest of the|rest of my)(?: open| browser)* {TABS}(?:,? except(?: for)? (?P<keep>.+?))?"
            ),
            "i",
        ),
        Re::new(
            &format!(
                "(?:just )?(?:keep|leave) (?:only |just )?(?P<keep>.+?)(?: open| alone)?,? (?:(?:and|then|also) )+{SHUT} (?:all |every )?(?:of )?(?:the |my )?(?:other |others |remaining |rest(?: of the)? |else )?(?:open )?{TABS}"
            ),
            "i",
        ),
        Re::new(
            r"(?P<keep>.+?)(?:-?ஐ)? (?:மட்டும்(?: \S*(?:ட்டு|சு|து))?|தவிர)\s+(?:\S+ )*?(?:tabs?|டேப்)\S*\s+(?:\S+ )*?(?:close|remove|delete|clear|மூடு|மூடிடு|க்ளோஸ்)\S*(?: \S+)?",
            "i",
        ),
    ]
});

pub static THIS_TAB: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:the |my )?(?:this|that|current|active|front|one i.?m on|open)(?: one| tab| page)*|(?:the )?one (?:in front|i.?m on)",
        "i",
    )
});

pub const OUT: &[&str] = &[
    "minimize",
    "minimize_all",
    "focus",
    "close",
    "settings",
    "new_tab",
    "select_tab",
    "next_tab",
    "prev_tab",
    "reopen_tab",
    "close_tab",
];

pub const OUT_ROUTES: &[&str] = &[
    "open_app",
    "open_site",
    "switch",
    "new_tab",
    "search",
    "app_type",
    "calculate",
    "transport",
];

/// Buttons of a question inside an app's own window. A second window needs no such list.
pub static ANSWERS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:do not|dont) save|save(?: all| as| changes)?|discard(?: changes| all)?|yes|no|cancel|leave|stay|quit(?: anyway)?|close(?: anyway| all| tabs)?|exit|keep(?: open)?|ok",
        "i",
    )
});

pub const CAPTION: &[&str] = &[
    "close",
    "minimize",
    "maximize",
    "restore",
    "system",
    "system menu bar",
];

pub static YES: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"(?:yes|yeah|yep|sure|ok|okay|agree|do it)\b", ""));

pub static NO: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:no|nope|refuse)\b", ""));

pub static STAY: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:leave|keep|go back|cancel|stay|nothing|not now|never ?mind)\b",
        "",
    )
});

pub const PLANNER_LINE: &str = r#"open "minimize ChatGPT" / open "close tab" / open "scroll down" / open "switch to Notepad"  (window control for any app: minimize, maximize, restore, close, switch to, scroll, new/next/close tab, move to other monitor)
"#;

pub static CLOSE_WORDS: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"\b(close|quit|exit|shut|kill|terminate|dismiss)\b", "i"));

pub static ACTION: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^(?:open|close|quit|exit|play|pause|resume|stop|search|find|look|type|write|enter|click|press|scroll|minimi[sz]e|maximi[sz]e|restore|go|switch|show|bring|move|snap|send|reply|forward|download|save|copy|paste|cut|undo|redo|select|delete|remove|calculate|compute|read|tell|what|what's|whats|how|why|who|when|where|which|is|are|can|could|do|does|summari[sz]e|explain|describe|check|help|make|create|add|refresh|reload|next|previous|back|zoom|mute|unmute|turn|set|change|drag|fill|launch|start|run|new|skip|rename|sort|translate|write|draft|compose|email|mail|call|book|watch|listen|navigate|visit|focus|activate|hide|reopen|print|share|upload|attach|install|uninstall|lock|log|sign)\b",
        "i",
    )
});

pub static GREETING: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:hi|hello|hey|hey there|hiya|good (?:morning|afternoon|evening)|thanks|thank you|thanks a lot|cool|nice|great|ok|okay|yes|no|yeah|nope|hmm+|um+|uh+)",
        "i",
    )
});

pub const CLARIFY_PREFIX: &str = r#"I heard ""#;

fn exe_names(exe: &str) -> &'static [&'static str] {
    EXE_NAMES
        .iter()
        .find(|(one, _)| *one == exe)
        .map_or(&[], |(_, names)| names)
}

/// The names of all apps that this program belongs to.
fn owned(exe: &str) -> impl Iterator<Item = &'static str> {
    L::APPS
        .iter()
        .filter(move |(_, app)| app[1] == exe)
        .map(|(name, _)| *name)
}

/// What a window is called for the user. `made`: the name that its program gives itself, "" when there is none.
pub fn display_name(w: &Window, made: &str) -> String {
    if let Some(name) = exe_names(&w.exe).first() {
        return name
            .title()
            .replace("Chatgpt", "ChatGPT")
            .replace("Vs ", "VS ");
    }
    if w.exe != "applicationframehost.exe" && !made.is_empty() {
        if made != made.low() {
            return made.into();
        }
        return title_parts(&w.title)
            .into_iter()
            .find(|part| part.low() == made)
            .unwrap_or_else(|| made.title());
    }
    title_parts(&w.title)
        .pop()
        .or_else(|| names_of(w, made).first().map(|name| name.title()))
        .unwrap_or_else(|| w.app().into())
}

pub fn title_parts(title: &str) -> Vec<String> {
    re!(r"\s+[-–—|]\s+")
        .split(title)
        .into_iter()
        .map(|p| p.bare().to_owned())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Whether somebody who wants something closed means the window with everything in it. “Close this” means what is in front
/// in it: one page of a browser, and not the other twenty.
pub fn whole(words: &str, w: &Window) -> bool {
    let mut names = vec![w.app().low()];
    names.extend(exe_names(&w.exe).iter().map(|n| (*n).to_owned()));
    names.extend(owned(&w.exe).map(Into::into));
    let parts = re!(r"[.,;\n]|\b(?:and|then|but)\b").split(words);
    let mut said = parts.into_iter().filter(|part| {
        CLOSING.has(part) && !re!(r"\b(?:don.?t|do not|never|not|without)\b", "i").has(part)
    });
    said.any(|part| {
        WHOLE.has(part)
            || names
                .iter()
                .any(|n| n.size() > 2 && Re::of(&format!(r"\b{}\b", escape(n)), "i").has(part))
    })
}

/// Every name a person might use for this window: app names, exe stem, title segments.
pub fn names_of(w: &Window, made: &str) -> Vec<String> {
    let mut names: Vec<String> = exe_names(&w.exe).iter().map(|n| (*n).to_owned()).collect();
    for name in owned(&w.exe) {
        if !names.iter().any(|n| n == name) {
            names.push(name.into());
        }
    }
    let stem = w.app().low();
    if stem != "applicationframehost" && stem != "explorer" && !names.contains(&stem) {
        names.push(stem);
    }
    if !made.is_empty() {
        names.push(made.into());
    }
    let parts = title_parts(&w.title);
    if let (Some(first), Some(last)) = (parts.first(), parts.last()) {
        names.push(last.low()); // usually the app ("... - Notepad", "ChatGPT")
        if !L::BROWSER_EXES.contains(&w.exe.as_str()) {
            names.push(first.low()); // the document or page
        }
    }
    unique(names.iter().map(|n| norm(n)))
        .into_iter()
        .filter(|n| !n.is_empty())
        .collect()
}

/// For a browser: the active page's title segments ("Gmail", "YouTube").
pub fn page_names(w: &Window) -> Vec<String> {
    let mut parts = title_parts(&re!(r"\s+and \d+ more pages?.*$", "i").sub("", &w.title));
    if parts.last().is_some_and(|last| {
        last.low()
            .starts_any(&["microsoft", "google chrome", "mozilla", "personal"])
    }) {
        parts.pop();
    }
    parts
        .iter()
        .map(|p| norm(p))
        .filter(|p| !p.is_empty())
        .collect()
}

pub fn norm(s: &str) -> String {
    let s = s.low().replace('&', " and ").replace('\u{200b}', "");
    re!(r"[^\w\s]").sub(" ", &s).squash()
}

fn skeleton(s: &str) -> String {
    let s = re!("[^a-z0-9]").sub("", s);
    s.head(1).to_owned() + &re!("[aeiouy]").sub("", s.tail(1))
}

/// 0..1 for a spoken phrase against one name. Tolerates spacing ("chat gpt"), filler words and mishearing ("strategy
/// pt") through letter and consonant-skeleton similarity.
pub fn similarity(phrase: &str, name: &str) -> f64 {
    let (p, n) = (norm(phrase), norm(name));
    if p.is_empty() || n.is_empty() {
        return 0.0;
    }
    if p == n {
        return 1.0;
    }
    let (pc, nc) = (p.replace(' ', ""), n.replace(' ', ""));
    if pc == nc {
        return 0.97;
    }
    let words = p.words();
    if n.words().iter().all(|t| words.contains(t)) {
        return if nc.size() >= 3 { 0.92 } else { 0.6 };
    }
    if pc.size() >= 3 && Re::of(&format!(r"\b{}\b", escape(&p)), "").has(&n) {
        return 0.85;
    }
    round_to(
        0.6 * difflib::ratio(&pc, &nc) + 0.4 * difflib::ratio(&skeleton(&pc), &skeleton(&nc)),
        3,
    )
}

pub fn content(phrase: &str) -> String {
    norm(phrase)
        .words()
        .into_iter()
        .filter(|w| !FILLER.contains(w))
        .collect::<Vec<_>>()
        .join(" ")
}

// ---- the action vocabulary

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Op {
    /// minimize maximize restore close focus scroll move snap minimize_all close_tab new_tab next_tab prev_tab reopen_tab
    /// select_tab back forward, settings (arg: the page), answer (target: the app that asks, arg: the button), full (arg:
    /// on or off): the video in front over the whole screen
    pub kind: &'static str,
    /// Spoken target phrase ("this", "chat gpt", "the previous app").
    pub target: String,
    /// Scroll direction / monitor / side / tab name.
    pub arg: String,
    /// Scroll amount: bit, page, lot, top, bottom.
    pub amount: &'static str,
    /// The clause as heard.
    pub text: String,
}

impl Op {
    fn new(
        kind: &'static str,
        target: impl Into<String>,
        arg: impl Into<String>,
        text: &str,
    ) -> Op {
        Op {
            kind,
            target: target.into(),
            arg: arg.into(),
            amount: "",
            text: text.into(),
        }
    }

    pub fn label(&self) -> String {
        let head = match self.kind {
            "close_tab" => "Close tab".into(),
            "close_others" => format!(
                "Keep only {}",
                if self.arg.is_empty() {
                    "this tab"
                } else {
                    &self.arg
                }
            ),
            "new_tab" => "New tab".into(),
            "next_tab" => "Next tab".into(),
            "prev_tab" => "Previous tab".into(),
            "reopen_tab" => "Reopen closed tab".into(),
            "select_tab" => "Switch tab".into(),
            "minimize_all" => "Show desktop".into(),
            "focus" => "Switch to".into(),
            "move" => "Move".into(),
            "snap" => "Snap".into(),
            "settings" => "Settings".into(),
            "answer" => "Answer".into(),
            "full" if self.arg == "on" => "Full screen".into(),
            "full" => "Leave full screen".into(),
            kind => kind.title(),
        };
        let tail = if ["scroll", "select_tab", "close_tab", "move", "snap"].contains(&self.kind) {
            &self.arg
        } else if ["browser", "it", "this"].contains(&norm(&self.target).as_str()) {
            ""
        } else {
            &self.target
        };
        format!("{head} {tail}").bare().into()
    }
}

pub fn clean(text: &str) -> String {
    let mut t = text.bare().strip("\"'").to_owned();
    loop {
        let next = LEAD.sub("", &t).bare().to_owned();
        if next == t {
            break;
        }
        t = next;
    }
    let t = TRAIL.sub("", t.rstrip("?.! "));
    // misheard
    re!(
        r"\b((?:close|shut|open|reopen|new|next|previous|last|other|current|this|that|the|my) )tap\b(?=$| (?:in|on|of|please)\b)",
        "i"
    )
    .sub(r"\1tab", t.bare())
}

fn obj(s: &str) -> String {
    re!(r"\s+(?:window|app|application|program)$", "i").sub("", s.strip(" ,."))
}

/// (what the answer has to name, the question) for a request that would leave the user without an ear.
pub fn deaf(text: &str) -> Option<(&'static str, String)> {
    let said = clean(text).low();
    DEAF.iter().find_map(|(pattern, word, told)| {
        let m = pattern.full(&said)?;
        let told = if !told.is_empty() {
            told
        } else if m.groups().contains(&Some("bluetooth")) {
            "A microphone that uses Bluetooth can't hear you after that."
        } else {
            "Without the internet I understand only simple commands, and maybe nothing at all."
        };
        Some((*word, format!("{told} Shall I?")))
    })
}

/// The settings page that this asks for, or "".
fn page(t: &str) -> &'static str {
    for (page, about) in PAGES {
        let words = about[1];
        let asks = format!(
            r"(?:(?:open|show|go to|show me|open up) )?(?:(?:the|my|windows) )*(?:{words}) (?:settings|options)|(?:open|show|go to) (?:the )?settings (?:for|of) (?:the )?(?:{words})"
        );
        if Re::of(&asks, "").is(t) {
            return page;
        }
        let on = if *page == "network-airplanemode" {
            "off|disable|deactivate"
        } else {
            "on|enable|activate"
        };
        let turns = format!(
            r"(?:(?:turn|switch) )?(?:{on}) (?:(?:the|my) )?(?:{words})|(?:turn|switch) (?:(?:the|my) )?(?:{words}) (?:{on})|(?:re)?connect(?: me)?(?: to)? (?:(?:the|my) )?(?:{words})"
        );
        if SWITCHES.contains(page) && Re::of(&turns, "").is(t) {
            return page;
        }
    }
    ""
}

pub fn parse_clause(c: &str) -> Option<Op> {
    let t = re!(r"\s+").sub(" ", &c.bare().low());
    let t = t.as_str();
    if t.is_empty() || deaf(t).is_some() {
        return None;
    }
    let simple = |kind, target: &str| Some(Op::new(kind, target, "", c));
    let page = page(t);
    if !page.is_empty() {
        return Some(Op::new("settings", "", page, c));
    }
    // --- everything at once
    if re!(r"(?:minimi[sz]e|hide) (?:all|everything|all (?:the )?(?:windows|apps))|show (?:me )?(?:the )?desktop|go to (?:the )?desktop").is(t) {
        return simple("minimize_all", "");
    }
    // --- tabs (browsers)
    let or_browser = |name: &str| {
        let name = obj(name);
        if name.is_empty() {
            "browser".into()
        } else {
            name
        }
    };
    if let Some(m) =
        re!(r"(?:close|shut|dismiss|kill|exit) (?:out of )?(?:(this|the|that|current|active|my) )?(.{0,60}?) ?tab(?: (?:in|on|of) (?:the )?(.+))?").full(t)
    {
        let name = m[2].bare();
        if re!(r"\b(?:all|other|others|every|except|tabs)\b").has(name) {
            return None;
        }
        let name = if ["current", "active", "this", "browser", "the"].contains(&name) { "" } else { name };
        return Some(Op::new("close_tab", or_browser(&m[3]), name, c));
    }
    if let Some(m) = re!(r"(?:(?:open|create|make|add|start) )?(?:a )?new (?:browser )?tab(?: (?:in|on) (?:the )?(.+))?").full(t) {
        return simple("new_tab", &or_browser(&m[1]));
    }
    if re!(r"(?:(?:go|switch|move) to )?(?:the )?next tab").is(t) {
        return simple("next_tab", "browser");
    }
    if re!(r"(?:(?:go|switch|move) (?:back )?to )?(?:the )?(?:previous|prior) tab").is(t) {
        return simple("prev_tab", "browser");
    }
    if re!(r"(?:reopen|restore|bring back|undo close|open again)(?: the)?(?: last)?(?: closed)? tab|reopen (?:the )?(?:last )?(?:closed )?tab").is(t) {
        return simple("reopen_tab", "browser");
    }
    if let Some(m) =
        re!(r"(?:switch|go|change|jump|move) (?:over )?to (?:the )?(.{1,60}?) tab").full(t)
    {
        return Some(Op::new("select_tab", "browser", m[1].bare(), c));
    }
    // --- page history (browsers)
    if re!(r"(?:go|navigate|page) back(?: a page| one page| a step)?|back").is(t) {
        return simple("back", "current");
    }
    if re!(r"(?:go|navigate|page) forward(?: a page| one page)?|forward").is(t) {
        return simple("forward", "current");
    }
    // --- scrolling (any app)
    let general = re!(
        r"(?:scroll|page|move)(?: (?:the )?(?:page|screen|window|view|it|this|that|content))?(?: (?:all the way|right))? (up|down|to the top|to the bottom|top|bottom)(?: (a (?:little )?bit|a little|slightly|a lot|more|one page|a page|by a page|(?:\d+|two|three|four|five) (?:times|pages)))?(?: (?:in|on|of) (?:the )?(.+))?"
    );
    let named = re!(r"scroll (.+?) (up|down|to the top|to the bottom)()");
    let scroll = general
        .full(t)
        .map(|m| (m[3].to_owned(), m[1].to_owned(), m[2].to_owned()));
    if let Some((target, way, much)) = scroll.or_else(|| {
        named
            .full(t)
            .map(|m| (m[1].to_owned(), m[2].to_owned(), String::new()))
    }) {
        let mut amount = if way.contains("top") {
            "top"
        } else if way.contains("bottom") {
            "bottom"
        } else if re!("bit|little|slightly").has(&much) {
            "bit"
        } else if re!(r"lot|more|\d|two|three|four|five").has(&much) {
            "lot"
        } else {
            "page"
        };
        let up = way.starts_with("up") || way.contains("top");
        if re!(r"\ball the way\b").has(t) {
            amount = if up { "top" } else { "bottom" };
        }
        return Some(Op {
            amount,
            ..Op::new("scroll", obj(&target), if up { "up" } else { "down" }, c)
        });
    }
    // --- monitors and snapping
    if let Some(m) =
        re!(r"(?:move|put|send|throw|drag) (.+?) to (?:the )?(other|next|left|right|primary|main|second|first|1st|2nd|\d) (?:monitor|screen|display)").full(t)
    {
        return Some(Op::new("move", obj(&m[1]), &m[2], c));
    }
    if let Some(m) = re!(r"(?:snap|move|put|dock) (.+?) (?:to )?(?:the )?(left|right)(?: side| half)?(?: of the screen)?").full(t) {
        return Some(Op::new("snap", obj(&m[1]), &m[2], c));
    }
    // --- a video over the whole screen, and back
    static SMALL: LazyLock<Re> = LazyLock::new(|| {
        let video = &*VIDEO;
        Re::new(
            &format!(
                r"(?:leave|exit|quit|end|close|stop|cancel|(?:get|go|come) out of|(?:turn|switch) off) {FULL_SCREEN}|{FULL_SCREEN} off|make {video} (?:small(?:er)?|normal)(?: again)?"
            ),
            "",
        )
    });
    static LARGE: LazyLock<Re> = LazyLock::new(|| {
        let video = &*VIDEO;
        Re::new(
            &format!(
                r"(?:(?:go|switch|change) (?:in ?to |to )?|enter |turn on )?{FULL_SCREEN}(?: {video})?|(?:i want |i'd like )?(?:(?:put|show|watch|play|open|see|have|set|make|get) )?{video} (?:(?:in|on|to|into) )?{FULL_SCREEN}|(?:enlarge|maximi[sz]e) {FILM}|make {FILM} (?:bigger|larger|big|large)"
            ),
            "",
        )
    });
    if SMALL.is(t) {
        return Some(Op::new("full", "this", "off", c));
    }
    if LARGE.is(t) {
        return Some(Op::new("full", "this", "on", c));
    }
    // --- window state (any app)
    if let Some(m) = re!(r"(?:minimi[sz]e|hide|put away)(?: (.+))?").full(t) {
        let what = obj(&m[1]);
        if re!(r"(?:(?:this|the|that|current|my) )?(?:.+ )?tab").is(&what) {
            let own = re!("(?:this|the|current|my)? ?tab$").starts(&what);
            return simple(
                "minimize",
                &if own {
                    "this browser".into()
                } else {
                    re!(r"\s*tab$").sub("", &what)
                },
            );
        }
        return simple("minimize", if what.is_empty() { "this" } else { &what });
    }
    if let Some(m) = re!(r"(?:maximi[sz]e|enlarge|full ?screen)(?: (.+))?|make (.+?) (?:full ?screen|bigger|maximi[sz]ed|big)").full(t) {
        let said = if m[1].is_empty() { &m[2] } else { &m[1] };
        // that is no window
        let inside = re!(r"\b(?:text|letters?|fonts?|words?|writing|page|website|pictures?|images?|photos?|pointer|cursor|mouse|icons?|everything)$");
        if !inside.has(said) {
            let what = obj(said);
            let short = re!(r"\s*tab$").sub("", &what);
            let what = if short.is_empty() { what } else { short };
            return simple("maximize", if what.is_empty() { "this" } else { &what });
        }
    }
    if let Some(m) =
        re!(r"(?:restore|un-?minimi[sz]e|un-?maximi[sz]e|bring back|unhide)(?: (.+))?").full(t)
    {
        let what = obj(&m[1]);
        return simple("restore", if what.is_empty() { "it" } else { &what });
    }
    if let Some(m) =
        re!(r"(?:close|quit|exit|shut down|shut|kill|terminate|dismiss)(?: out of)? (.+)").full(t)
    {
        let what = obj(&m[1]);
        static THE_PC: LazyLock<Re> = LazyLock::new(|| Re::new(PC, ""));
        if re!(r"\b(?:all|every|everything|other|others|and|then)\b").has(&what) || THE_PC.is(&what)
        {
            return None;
        }
        return simple("close", &what);
    }
    let goes = re!(
        r"(switch|go|go back|change|return|jump|flip|move) (?:over |back )?to (.+)|(focus|activate|bring up|bring forward|bring|show me|show) (.+?)(?: to (?:the )?front| up| forward)?"
    );
    if let Some(m) = goes.full(t) {
        let what = obj(if m[2].is_empty() { &m[4] } else { &m[2] });
        let verb = if m[1].is_empty() { &m[3] } else { &m[1] };
        if re!(r"\b(?:tab|page|website|site|link|url|top|bottom|and|then)\b").has(&what)
            || re!(r"https?:|www\.").starts(&what)
            || re!(r"\.[a-z]{2,24}(?:/|$)").has(&what)
        {
            return None;
        }
        // An unqualified destination can be a location inside the current app. Leave that choice to the planner unless the
        // user names a window explicitly.
        let explicit = re!(r"\b(?:window|app|application|program)$").has(t);
        if verb == "switch"
            && is_name(&what)
            && !EXE_NAMES
                .iter()
                .any(|(_, names)| names.contains(&what.as_str()))
            && L::app(&L::normalize(&what)).is_none()
            && !explicit
        {
            return None;
        }
        if [
            "go", "go back", "jump", "return", "move", "change", "show", "show me",
        ]
        .contains(&verb)
            && is_name(&what)
            && !explicit
        {
            return None;
        }
        let site = L::resolve_url(&what).is_some()
            && ["go", "show", "show me", "bring up"].contains(&verb);
        return Some(Op::new("focus", what, if site { "site" } else { "" }, c));
    }
    if re!(r"switch back|go back to (?:the )?(?:previous|last|other) (?:app|window)|previous (?:app|window)|switch (?:apps|windows)|alt tab|the other (?:app|window)").is(t) {
        return simple("focus", "the previous app");
    }
    None
}

/// “Close all tabs except YouTube Music”, “keep only this one and close the rest”: which tab stays, "" for the one in
/// front. None when it is something else.
pub fn others(text: &str) -> Option<Op> {
    let t = re!(r"\s+").sub(" ", &text.bare().rstrip(".!? ").low());
    let t = re!(r"^(?:(?:yeah|yes|okay|ok|now|so|and|then|please|just|can you|could you|i want you to|uh|um)[\s,.]+)+").sub("", &t);
    let m = KEEPS.iter().find_map(|pattern| pattern.full(&t))?;
    let keep = re!(r"^(?:the|my|only|just)\s+|\s+(?:tab|page|one|open)$")
        .sub("", m.n("keep").strip(" ,."));
    let keep = keep.bare();
    if re!(r"\b(?:and|then|also)\b").has(keep) {
        return None; // two tabs, or something else is wanted as well
    }
    Some(Op::new(
        "close_others",
        "browser",
        if THIS_TAB.is(keep) { "" } else { keep },
        text,
    ))
}

/// One step of a chain: a desktop operation, or a plain step of the router.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Op(Op),
    Plan(Box<Plan>),
}

/// The whole request as a chain of desktop operations, optionally mixed with plain router steps ("open Edge and maximize
/// it"). None when any part is something else; the request then goes to the other routes or the planner unchanged.
pub fn plan(text: &str, apps: Option<&Apps>) -> Option<Vec<Item>> {
    let t = clean(text);
    if t.is_empty() || t.size() > 240 || t.contains('\n') {
        return None;
    }
    if let Some(one) = others(&t) {
        return Some(vec![Item::Op(one)]);
    }
    let mut items = vec![];
    for c in SPLIT.split(&t).into_iter().filter(|c| !c.bare().is_empty()) {
        let c = clean(c);
        if let Some(op) = parse_clause(&c) {
            items.push(Item::Op(op));
            continue;
        }
        let p = router::parse(&c, apps?)?;
        if !ROUTER_KINDS.contains(&p.kind.as_str()) || !p.play.is_empty() || !p.then.is_empty() {
            return None;
        }
        items.push(Item::Plan(Box::new(p)));
    }
    let any = items.iter().any(|i| matches!(i, Item::Op(_)));
    (any && items.len() <= 4).then_some(items)
}

pub fn parse(text: &str) -> Option<Vec<Op>> {
    plan(text, None)?
        .into_iter()
        .map(|i| if let Item::Op(op) = i { Some(op) } else { None })
        .collect()
}

/// A reply to one of our questions: (chain, override name). The override applies to the first named target that was
/// uncertain. An empty chain means the user said no.
pub fn continuation(text: &str, apps: Option<&Apps>) -> (Option<Vec<Item>>, String) {
    const ASKED: &str = "\nYou asked: ";
    const ANSWERED: &str = "\nThe user answered: ";
    let none = (None, String::new());
    let (Some((original, _)), Some((_, rest))) = (text.split_once(ASKED), text.rsplit_once(ASKED))
    else {
        return none;
    };
    let Some((question, answer)) = rest.split_once(ANSWERED) else {
        return none;
    };
    let Some(items) = plan(original, apps) else {
        return none;
    };
    let button = answered(answer, question);
    if !button.is_empty() {
        let n = items
            .iter()
            .position(|i| matches!(i, Item::Op(op) if op.kind == "close"))
            .unwrap_or(0);
        let mut chain = vec![Item::Op(Op::new(
            "answer",
            question.split(" asks: ").next().unwrap_or(""),
            button,
            answer,
        ))];
        chain.extend(items.into_iter().skip(n + 1));
        return (Some(chain), String::new());
    }
    if !re!("(?:Do you mean|Which window)").starts(question) {
        return none;
    }
    let a = clean(answer).low();
    if re!("no|nope|cancel|never ?mind|forget it|stop|none|neither").is(&a) {
        return (Some(vec![]), String::new());
    }
    if let Some(named) = re!(r#""([^"]+)""#).search(question)
        && re!("(?:yes|yeah|yep|yup|sure|correct|right|that one|do it|ok|okay)(?: .*)?").is(&a)
    {
        return (Some(items), named[1].into());
    }
    (Some(items), clean(answer))
}

// ---- the ways out of a window that is closed to the app

/// A command that Windows carries out alone, without the model and without a look at the page.
pub fn local(text: &str, apps: &Apps) -> bool {
    router::parse(text, apps).is_some() || plan(text, Some(apps)).is_some()
}

/// A command that begins by leading away from the window in front and does nothing in it.
pub fn leaves(text: &str, apps: &Apps) -> bool {
    match plan(text, Some(apps)).and_then(|items| items.into_iter().next()) {
        Some(Item::Op(op)) => OUT.contains(&op.kind),
        Some(Item::Plan(p)) => OUT_ROUTES.contains(&p.kind.as_str()),
        None => router::parse(text, apps).is_some_and(|p| OUT_ROUTES.contains(&p.kind.as_str())),
    }
}

/// True for a real name ("chatgpt"), False for references ("it", "this", "the previous app").
pub fn is_name(target: &str) -> bool {
    let c = re!(r"\b(?:previous|prior|other|last|used|before|earlier|back|browser)\b")
        .sub("", &content(target));
    !c.bare().is_empty()
}

/// "&Don’t Save" and "do not save" as one: "dont save".
pub fn plain(s: &str) -> String {
    let s = re!(r"\(&?\w\)$").sub("", s).replace('_', " ");
    re!(r"\bdo not\b").sub("dont", &re!(r"[^\w ]").sub("", &s).casefold().squash())
}

/// What an app asks, for the ear. "Yes" and "no" are never said: the answer would be taken for an echo.
pub fn question(name: &str, text: &str, buttons: &[String]) -> String {
    let text = if text.is_empty() || !withheld(text, "").is_empty() {
        "It wants an answer before it closes.".into()
    } else if text.ends_with(['.', '?', '!', ':']) {
        text.to_owned()
    } else {
        format!("{text}.")
    };
    let short: Vec<String> = buttons.iter().map(|b| plain(b)).collect();
    let mut told: Vec<String> = buttons
        .iter()
        .zip(&short)
        .filter(|(_, p)| !["yes", "no", "cancel"].contains(&p.as_str()))
        .map(|(b, _)| format!("“{}”", b.strip("&")))
        .collect();
    if short.iter().any(|p| p == "cancel") {
        told.push("“leave it open”".into());
    }
    let ways = match told.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, first)) => format!("{} or {last}", first.join(", ")),
        None => String::new(),
    };
    if short.iter().any(|p| p == "yes" || p == "no") {
        let also = if ways.is_empty() {
            String::new()
        } else {
            format!(" You can also say {ways}.")
        };
        return format!("{name} asks: {text} Shall I agree?{also}");
    }
    format!("{name} asks: {text} Say {ways}.")
}

/// The button that this answer to an app's question names. "" when it names none.
pub fn answered(text: &str, question: &str) -> String {
    let Some(asked) = re!(
        r".+? asks: .*?(Shall I agree\?)?(?: You can also say| Say)?((?: “[^”]+”,?(?: or)?)*)\.?",
        "s"
    )
    .full(question) else {
        return String::new();
    };
    let key = plain(text);
    let mut names = re!("“([^”]+)”").all(asked.g(2));
    names.sort_by_key(|name| std::cmp::Reverse(name.size()));
    let refused = re!(r"\b(?:dont|not|never|without)\b").has(&key);
    for name in &names {
        let short = plain(name);
        if short != "leave it open"
            && Re::of(&format!(r"\b{}\b", escape(&short)), "").has(&key)
            && (!refused || short.contains("dont"))
        {
            return (*name).into();
        }
        if short == "dont save"
            && re!(r"\bdiscard|without saving|throw (?:it|them) away").has(&key)
            && !re!(r"\b(?:dont|not|never)\b").has(&key)
        {
            return (*name).into();
        }
    }
    if asked[2].contains("“leave it open”") && STAY.has(&key) {
        return "Cancel".into();
    }
    if asked[1].is_empty() {
        return String::new();
    }
    if YES.starts(&key) {
        "Yes".into()
    } else if NO.starts(&key) {
        "No".into()
    } else {
        String::new()
    }
}

/// Recognizes a fresh instruction while preserving short clarification answers.
pub fn starts_request(text: &str) -> bool {
    let request = clean(text);
    !request.is_empty()
        && ACTION.starts(&request)
        && (request.words().len() > 1
            || [
                "back", "pause", "resume", "refresh", "reload", "undo", "redo",
            ]
            .contains(&request.casefold().as_str()))
}

/// A short utterance with no request in it (often a stray or misheard phrase): reply instead of letting the planner guess
/// an action. Returns (status, message) or None.
pub fn unclear(text: &str, apps: &Apps) -> Option<(&'static str, String)> {
    const HELLO: &str = "Hi! What would you like me to do?";
    if text.contains('\n') {
        return None;
    }
    let t = clean(text);
    let raw = text.bare().rstrip("?.! ");
    if t.is_empty() {
        return (GREETING.is(raw) || raw.is_empty()).then(|| ("done", HELLO.into()));
    }
    if GREETING.is(&t) {
        return Some(("done", HELLO.into()));
    }
    let few = re!(r"[\w']+").iter(&t).count() <= 2;
    if few
        && !ACTION.starts(&t)
        && apps.resolve(&t).is_none()
        && L::resolve_url(&t).is_none()
        && L::site(&norm(&t)).is_none()
    {
        return Some((
            "asked",
            format!("{CLARIFY_PREFIX}{t}\". What would you like me to do?"),
        ));
    }
    None
}
