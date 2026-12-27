//! From one app or window to another. Every open window is known by what Windows calls its program and by its title, so nobody has to look for it
//! in the taskbar, and an app that nobody has listed is as easy to reach as Edge. The titles are compared on this PC.

use crate::{
    Body, Done,
    windows::{app_windows, display_name, made},
    world::World,
};
use xenode_mind::{
    launcher::{self, SITES, normalize},
    names::sound,
    privacy::masked,
    window::Window,
    window_actions::{EXE_NAMES, FILLER, GENERIC, norm, similarity, title_parts},
};
use xenode_py::{Str, difflib, re, unique};
use xenode_screen::windows::asks_to_sign_in;

const NTH: &[(&str, usize)] = &[
    ("first", 1),
    ("second", 2),
    ("third", 3),
    ("fourth", 4),
    ("fifth", 5),
    ("sixth", 6),
    ("1st", 1),
    ("2nd", 2),
    ("3rd", 3),
    ("4th", 4),
    ("5th", 5),
    ("6th", 6),
];
const OTHER: &[&str] = &["other", "another", "next", "different"];
const FILL: &[&str] = &[
    "to", "for", "with", "and", "please", "called", "named", "number", "is",
];
/// So many apps are told, and so much of a title.
const APPS: usize = 12;
const LONG: usize = 60;
const MORE: &str = r"[,;:]|\b(?:and|then|but|not|don.?t|tabs?|pages?|sites?|websites?|links?|posts?|chats?|messages?|folders?|files?|videos?|songs?|buttons?|settings?|new)\b";

/// How somebody has said which window they mean.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum How {
    #[default]
    None,
    Number,
    Other,
    Title,
    App,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// The one that is meant.
    pub win: Option<Window>,
    /// The windows of the app that is meant, when it is not clear which.
    pub several: Vec<Window>,
    /// From 0 to 1.
    pub sure: f64,
    pub how: How,
}

/// The windows that are open, seen from the one in front.
pub struct Open<'a> {
    pub world: &'a dyn World,
    /// The process of the desk.
    pub own: u32,
}

/// The windows of one app keep their order, whichever was used last: “the second one” stays the second one.
pub type Group = (String, Vec<Window>);

impl Open<'_> {
    /// What a person would call an open window, the one in front first.
    pub fn windows(&self) -> Vec<Window> {
        let mut all = app_windows(self.world, self.own);
        all.retain(|w| {
            !self.world.is_tool(w.hwnd)
                && !self.world.is_float(w)
                && self.world.protected(Some(w)).is_none()
        });
        all
    }

    /// What the app may be called, without what stands in this window.
    pub fn app_names(&self, w: &Window) -> Vec<String> {
        let mut names = vec![display_name(self.world, w)];
        let listed = EXE_NAMES.iter().find(|(exe, _)| *exe == w.exe);
        names.extend(
            listed
                .iter()
                .flat_map(|(_, all)| all.iter().map(|n| (*n).to_owned())),
        );
        names.extend(
            launcher::APPS
                .iter()
                .filter(|(_, app)| app[1] == w.exe)
                .map(|(name, _)| (*name).to_owned()),
        );
        names.push(made(self.world, w));
        let app = w.app();
        if ![
            "applicationframehost",
            "explorer",
            "javaw",
            "python",
            "pythonw",
        ]
        .contains(&&*app.low())
        {
            names.push(app.to_owned());
        }
        let mut names = unique(names.iter().map(|n| norm(n)));
        names.retain(|n| !n.is_empty());
        names
    }

    /// The title without the name of the app.
    pub fn title(&self, w: &Window) -> String {
        let text =
            re!(r"\s+and \d+ more pages?\b.*$", "i").sub("", &w.title.replace('\u{200b}', ""));
        let mut parts = title_parts(&text);
        let mut names = self.app_names(w);
        names.push("personal".into());
        while parts.len() > 1
            && names
                .iter()
                .any(|name| similarity(&parts[parts.len() - 1], name) > 0.9)
        {
            parts.pop();
        }
        re!(r"^\(\d+\)\s*").sub("", &parts.join(" - "))
    }

    pub fn groups(&self) -> Vec<Group> {
        let mut out: Vec<Group> = vec![];
        for w in self.windows() {
            let name = display_name(self.world, &w);
            match out.iter_mut().find(|(one, _)| *one == name) {
                Some((_, some)) => some.push(w),
                None => out.push((name, vec![w])),
            }
        }
        for (_, some) in &mut out {
            some.sort_by_key(|w| w.hwnd);
        }
        out
    }

    pub fn quoted(&self, w: &Window) -> String {
        let text = self.title(w);
        let end = if text.size() > LONG { "…" } else { "" };
        format!("\"{}{end}\"", masked(text.head(LONG as isize), false))
    }

    pub fn numbered(&self, name: &str, some: &[Window], front: isize) -> String {
        let one = |(n, w): (usize, &Window)| {
            let here = if w.hwnd == front { " in front" } else { "" };
            format!("{name} {} {}{here}", n + 1, self.quoted(w))
        };
        some.iter()
            .enumerate()
            .map(one)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// What is open besides the window in front, for the model. The titles only of apps with several windows: there somebody has to choose.
    pub fn told(&self, front: isize) -> Vec<String> {
        self.groups()
            .into_iter()
            .filter(|(_, some)| some.len() > 1 || some[0].hwnd != front)
            .take(APPS)
            .map(|(name, some)| {
                if some.len() > 1 {
                    let all = self.numbered(&name, &some, front);
                    format!("{name} with {} windows: {all}", some.len())
                } else {
                    name
                }
            })
            .collect()
    }

    /// How many of these words the title has, when it has nearly all of them.
    fn titled(&self, words: &[String], w: &Window) -> usize {
        let names = self.app_names(w);
        let named: Vec<&str> = names.iter().flat_map(|name| name.words()).collect();
        let title = norm(&self.title(w));
        let there = title.words();
        let words: Vec<&String> = words
            .iter()
            .filter(|word| !named.contains(&&***word) || there.contains(&&***word))
            .collect();
        let hits = words
            .iter()
            .filter(|word| there.iter().any(|one| same(word, one)))
            .count();
        if !words.is_empty() && hits as f64 >= 0.8 * words.len() as f64 {
            hits
        } else {
            0
        }
    }

    /// Which open window is meant by these words, of the model or of the user.
    pub fn find(&self, words: &str) -> Found {
        let said: Vec<String> = norm(words)
            .words()
            .iter()
            .map(|w| (*w).to_owned())
            .collect();
        let nth = |word: &str| NTH.iter().find(|(one, _)| *one == word).map(|one| one.1);
        let mut number = said.iter().find_map(|word| nth(word)).unwrap_or(0);
        let other = said.iter().any(|word| OTHER.contains(&&**word));
        let mut rest: Vec<String> = said
            .into_iter()
            .filter(|word| {
                let word = &&**word;
                !FILLER.contains(word)
                    && !FILL.contains(word)
                    && nth(word).is_none()
                    && !OTHER.contains(word)
            })
            .collect();
        let last = match rest.last() {
            Some(word) if rest.len() > 1 && re!("[1-9]").is(word) => word.parse().unwrap_or(0),
            _ => 0,
        };
        let some = self.groups();
        let here = self.world.foreground().map_or(0, |w| w.hwnd);
        if some.is_empty() || rest.is_empty() {
            return Found::default();
        }
        // How well each app fits, the best one first
        let app = |phrase: &str| {
            let mut all: Vec<(f64, &Vec<Window>)> = some
                .iter()
                .map(|(_, wins)| {
                    let fits = self.app_names(&wins[0]).into_iter().map(|name| {
                        let weight = if GENERIC.contains(&&*name) { 0.85 } else { 1.0 };
                        similarity(phrase, &name) * weight
                    });
                    (fits.fold(0.0, f64::max), wins)
                })
                .collect();
            all.sort_by(|a, b| b.0.total_cmp(&a.0));
            all
        };
        let mut whole = app(&rest.join(" "));
        if last != 0 && number == 0 && whole[0].0 < 0.97 {
            number = last; // “Claude 2”
            rest.pop();
            whole = app(&rest.join(" "));
        }
        let (best, wins) = whole[0];
        if best < 0.97 && number == 0 {
            let mut hits: Vec<(usize, &Window)> = some
                .iter()
                .flat_map(|(_, one)| one)
                .map(|w| (self.titled(&rest, w), w))
                .collect();
            hits.sort_by_key(|one| std::cmp::Reverse(one.0));
            if hits[0].0 > 1 && (hits.len() == 1 || hits[0].0 > hits[1].0) {
                return Found {
                    win: Some(hits[0].1.clone()),
                    sure: (hits[0].0 as f64 / 3.0).min(1.0),
                    how: How::Title,
                    ..Found::default()
                };
            }
        }
        if best < 0.75 || whole.len() > 1 && best < 0.97 && best - whole[1].0 < 0.05 {
            return Found::default();
        }
        if number != 0 {
            return wins.get(number - 1).map_or(Found::default(), |win| Found {
                win: Some(win.clone()),
                sure: best,
                how: How::Number,
                ..Found::default()
            });
        }
        let several = |how| Found {
            several: wins.clone(),
            sure: best,
            how,
            ..Found::default()
        };
        if other {
            let left: Vec<&Window> = wins.iter().filter(|w| w.hwnd != here).collect();
            return if left.len() == 1 && left.len() < wins.len() {
                Found {
                    win: Some(left[0].clone()),
                    sure: best,
                    how: How::Other,
                    ..Found::default()
                }
            } else {
                several(How::Other)
            };
        }
        if wins.len() > 1 && wins.iter().any(|w| w.hwnd == here) {
            return several(How::App);
        }
        let win = self
            .windows()
            .into_iter()
            .filter(|w| wins.iter().any(|one| one.hwnd == w.hwnd))
            .min_by_key(|w| {
                (
                    asks_to_sign_in(&w.title),
                    self.world.state(w.hwnd).minimised,
                )
            });
        Found {
            win,
            sure: best,
            how: How::App,
            ..Found::default()
        }
    }

    /// The window that a sentence asks for so plainly that the model has nothing to decide. None: somebody has to think about it.
    pub fn clear(&self, said: &str) -> Option<isize> {
        let back = re!(
            r"(?:(?:ok(?:ay)?|now|please|and|can you)[\s,]+)*(?:(?:go|switch|change|jump)(?: back)? to (?:the )?(?:(?:previous|last|other) (?:app|window)|(?:app|window) (?:from )?before)|switch back|(?:the )?previous (?:app|window)|switch (?:apps|windows))",
            "i"
        );
        // “go to the second Claude window”, said as plainly as that
        let goes = re!(
            r"(?:(?:ok(?:ay)?|now|please|so|and|no|i said|i mean|i meant|yeah|can you|could you)[\s,]+)*(?:(?:go|switch|change|jump|move)(?: (?:back|over))? to|focus(?: on)?|bring up|(open|show)(?: me)?)\s+(.{2,90})",
            "i"
        );
        let said = said.squash();
        let said = said.strip(" .!?");
        if back.is(said) {
            return self.before(1).map(|w| w.hwnd);
        }
        let m = goes.full(said)?;
        if re!(MORE, "i").has(&m[2]) || re!(r"\.[a-z]{2,}\b|://", "i").has(&m[2]) {
            return None;
        }
        // “Freefall Windows voice …” is a title
        let named = re!(r"\b(?:windows?|apps?|applications?|programs?)\b", "i")
            .has(&re!(r"\bwindows (?=\w)", "i").sub("", &m[2]));
        if m.has(1) && !named
            || self.is_known(&normalize(&m[2]))
                && !self
                    .windows()
                    .iter()
                    .any(|w| self.app_names(w).contains(&norm(&m[2])))
        {
            return None; // “go to Microsoft To Do” is no wish for Microsoft Edge
        }
        let found = self.find(&m[2]);
        let win = found.win?;
        if self.world.foreground().is_some_and(|w| w.hwnd == win.hwnd) {
            return None;
        }
        let sure = found.sure;
        if found.how == How::App && !named && (0.88..0.97).contains(&sure) && self.alone(&m[2]) {
            return Some(win.hwnd); // “go to cloud code”: nothing else that is open sounds like it
        }
        let enough = match found.how {
            How::Number => named && sure >= 0.8,
            How::Other => sure >= 0.97 || named && sure >= 0.8,
            How::Title => sure >= 1.0 || named,
            How::App => sure >= if named { 0.8 } else { 0.97 },
            How::None => false,
        };
        enough.then_some(win.hwnd)
    }

    /// An app or a website of this name is known, whether it is open or not.
    fn is_known(&self, name: &str) -> bool {
        self.world.apps(false).id(name).is_some() || SITES.iter().any(|(one, _)| *one == name)
    }

    /// How well the best and the second best open app fit to this.
    fn sounds(&self, phrase: &str) -> Vec<(f64, String)> {
        let mut all: Vec<(f64, String)> = self
            .groups()
            .into_iter()
            .map(|(name, wins)| {
                let fits = self.app_names(&wins[0]).into_iter();
                (
                    fits.map(|n| similarity(phrase, &n)).fold(0.0, f64::max),
                    name,
                )
            })
            .collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        all
    }

    /// Only one of the open apps sounds like this.
    fn alone(&self, phrase: &str) -> bool {
        let all = self.sounds(phrase);
        all.len() < 2 || all[0].0 - all[1].0 >= 0.3
    }

    /// (what was heard, the open app that it sounds like) when somebody wants to go to an app and its name was not understood: “go to Charger PT”
    /// with ChatGPT open.
    pub fn nearly(&self, said: &str) -> Option<(String, String)> {
        let m = re!(
            r"\b(?:go|switch|change|jump|move|take me)(?: (?:back|over))? to (?:the |my )?(.{3,40}?)(?: (?:app|window|application))?\W*$|\b(?:open|show|bring up) (?:the |my )?(.{3,40}?)(?: (?:app|window|application))?\W*$",
            "i"
        );
        let said = said.squash();
        let m = m.search(&said)?;
        let phrase = if m[1].is_empty() { &m[2] } else { &m[1] };
        if phrase.is_empty() || re!(MORE, "i").has(phrase) || self.is_known(&normalize(phrase)) {
            return None;
        }
        let all = self.sounds(phrase);
        let (best, name) = all.first()?;
        ((0.66..0.97).contains(best) && (all.len() < 2 || best - all[1].0 >= 0.15))
            .then(|| (phrase.to_owned(), name.clone()))
    }

    /// The window that is to be minimised. Of an app with several of them the one that lies on top, unless a number or a title says another one.
    pub fn to_put_away(&self, words: &str) -> Option<Window> {
        let small = |w: &Window| self.world.state(w.hwnd).minimised;
        let found = self.find(words);
        if let Some(win) = &found.win
            && matches!(found.how, How::Number | How::Title | How::Other)
        {
            return (!small(win)).then(|| win.clone());
        }
        let wins = if found.several.is_empty() {
            found.win.into_iter().collect()
        } else {
            found.several
        };
        let names: Vec<String> = wins.iter().map(|w| display_name(self.world, w)).collect();
        (found.sure >= 0.8).then_some(())?;
        self.windows()
            .into_iter()
            .find(|w| names.contains(&display_name(self.world, w)) && !small(w))
    }

    /// The window that a sentence plainly wants put away: “minimize Claude”. None: somebody has to think about it.
    pub fn away(&self, said: &str) -> Option<isize> {
        let said = said.squash();
        let m = re!(
            r"(?:(?:ok(?:ay)?|now|please|so|and|can you|could you)[\s,]+)*(?:minimi[sz]e|hide|put away)\s+(.{2,60})",
            "i"
        )
        .full(said.strip(" .!?"))?;
        let other = re!(
            r"\d\s*%|\b(?:volume|music|sound|list|menu|panel|bar|all|everything|other|others)\b",
            "i"
        );
        if re!(MORE, "i").has(&m[1]) || other.has(&m[1]) {
            return None;
        }
        self.to_put_away(&m[1]).map(|w| w.hwnd)
    }

    /// The window that was used before the one in front, as Alt+Tab knows it.
    pub fn before(&self, steps: usize) -> Option<Window> {
        let here = self.world.foreground().map_or(0, |w| w.hwnd);
        let mut some = self.windows();
        some.retain(|w| w.hwnd != here);
        some.sort_by_key(|w| self.world.state(w.hwnd).minimised);
        let at = steps.min(some.len()).checked_sub(1)?;
        Some(some.swap_remove(at))
    }
}

fn same(a: &str, b: &str) -> bool {
    a == b || a.size() > 3 && (sound(a) == sound(b) || difflib::Matcher::text(a, b).ratio() >= 0.8)
}

impl Body {
    pub fn open_windows(&self) -> Open<'_> {
        Open {
            world: &*self.world,
            own: self.own,
        }
    }

    /// Bring a window to the front. (what came of it, whether it is there)
    pub fn reach(&self, w: &Window) -> Done<(String, bool)> {
        if !self.focus(w.hwnd, 1.5)? {
            return Ok((String::new(), false));
        }
        let open = self.open_windows();
        let name = display_name(open.world, w);
        let some = open
            .groups()
            .into_iter()
            .map(|(_, wins)| wins)
            .find(|wins| wins.iter().any(|one| one.hwnd == w.hwnd))
            .unwrap_or_else(|| vec![w.clone()]);
        let mut said = format!("{name} is in front");
        if some.len() > 1 {
            said += &format!(
                ", window {}. It has {} windows: {}",
                open.quoted(w),
                some.len(),
                open.numbered(&name, &some, w.hwnd)
            );
        }
        Ok((said, true))
    }
}
