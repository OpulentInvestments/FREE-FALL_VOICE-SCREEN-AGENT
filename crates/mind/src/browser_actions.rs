//! Browser commands that are clear by their words: scroll, make the window big, close a tab.

use std::sync::LazyLock;

use xenode_py::{Re, Str, re};

pub const BROWSERS: &[(&str, &str)] = &[
    ("edge", "msedge.exe"),
    ("chrome", "chrome.exe"),
    ("firefox", "firefox.exe"),
];

pub static PREFIX: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "^(?:(?:okay|ok|fine|alright|hey|freefall|please|just|now|go ahead and|can you|could you|would you|will you)[.,! ]+)+",
        "i",
    )
});

/// (what, which one or which way, program)
pub type Command = (String, String, String);

/// Composable operations. Arbitrary text is never interpreted as a shortcut.
pub fn intent(text: &str) -> Option<Vec<Command>> {
    let parts = re!(
        r"\s*(?:,?\s+and then\s+|,?\s+then\s+|\s+and\s+(?=maximi[sz]e|minimi[sz]e|restore|scroll))",
        "i"
    );
    let program = |name: &str| {
        BROWSERS
            .iter()
            .find(|(one, _)| *one == name)
            .map_or(String::new(), |(_, exe)| (*exe).into())
    };
    let mut commands: Vec<Command> = vec![];
    for part in parts.split(text.bare().rstrip("?.!")) {
        let phrase = PREFIX.sub("", part).bare().rstrip("?.!").low();
        if let Some(m) =
            re!(r"(?:please )?(?:scroll|page|move the page|go)(?: (?:this |the )?(?:page|screen))? (up|down)(?: (?:a bit|a little|one page|please|for me))?").full(&phrase)
        {
            commands.push(("scroll".into(), m[1].into(), String::new()));
            continue;
        }
        if let Some(m) =
            re!(r"(maximi[sz]e|minimi[sz]e|restore) (?:(?:the|this|my) )?(?:microsoft |google )?(edge|chrome|firefox|browser)(?: (?:browser|window))?").full(&phrase)
        {
            commands.push((m[1].replace("se", "ze"), String::new(), program(&m[2])));
            continue;
        }
        let tab = re!(
            r"(?:close|dismiss|shut|close out of) (?:(this|the|my|current|active) )?(?:(.{1,60}?) )?tab(?: (?:in|on) (edge|chrome|firefox))?(?: please| for me)?"
        );
        let m = tab.full(&phrase)?;
        let mut name = m[2].bare();
        if re!(r"\b(?:all|other|every|except|and|then|next|previous|last|first|left|right|not)\b")
            .has(name)
        {
            return None;
        }
        if ["browser", "current", "active"].contains(&name) {
            name = "";
        }
        let what = if !name.is_empty() && !["this", "current", "active"].contains(&&m[1]) {
            "named"
        } else {
            "close"
        };
        commands.push((what.into(), name.into(), program(&m[3])));
    }
    let closing = commands
        .iter()
        .filter(|c| ["close", "named"].contains(&c.0.as_str()))
        .count();
    (commands.len() <= 3 && closing <= 1).then_some(commands)
}

/// The website in the description of a tab: “web.whatsapp.com”. "" when there is none.
pub fn host_in(text: &str) -> String {
    re!(r"(?:https?://)?(?:www\.)?((?:[\w-]+\.)+[a-z]{2,}|localhost)(?![\w.-])")
        .matches(&text.bare().low())
        .map_or(String::new(), |m| m[1].into())
}
