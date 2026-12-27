//! Going somewhere: an app, a window, a website, another tab, and closing them again.

use crate::{
    Eyes, Next, Step,
    words::{BARS, CLOSES, FILE, FORM, NOTE, SHELL, TERMINALS},
};
use std::{collections::HashSet, sync::PoisonError};
use xenode_hands::{
    Done,
    input::{CTRL, DELETE, ENTER},
    runner::Runner,
    switching::How,
    windows::app_windows,
    world::Tab,
};
use xenode_lines::listed::{BROWSERS, Order, named};
use xenode_mind::{
    launcher::{BROWSER_EXES, SEARCH, SITES, resolve_url, search_url},
    privacy::tells,
    window::Window,
    window_actions::{Op, whole},
};
use xenode_py::{
    Re, Str, difflib, re,
    re::escape,
    url::{Url, quote, unquote_plus},
};

/// The host of an address without “www.”.
pub fn host(url: &str) -> String {
    let name = Url::split(url).map_or(String::new(), |one| one.hostname());
    name.without_start("www.").to_owned()
}

/// Whether the address that a browser shows belongs to this site.
pub fn at_home(shown: &str, site: &str) -> bool {
    !shown.is_empty() && host(&whole_address(shown)) == site
}

fn whole_address(shown: &str) -> String {
    if shown.contains("://") {
        shown.to_owned()
    } else {
        format!("https://{shown}")
    }
}

/// One of the big sites that can be opened by name anyway.
pub fn known_site(site: &str) -> bool {
    let sites = SITES.iter().map(|one| one.1.0);
    sites
        .chain(SEARCH.iter().map(|one| one.1))
        .map(host)
        .any(|one| site == one || site.ends_with(&format!(".{one}")))
}

/// The words of a text, without a sign between them.
fn parts(text: &str) -> Vec<String> {
    re!(r"[^\W_]+")
        .all(&text.casefold())
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// (what came of it, whether that is sure). "" when nothing was opened.
type Came = (String, bool);

fn sure(what: &str) -> Done<Came> {
    Ok((what.into(), true))
}

fn nothing() -> Done<Came> {
    Ok((String::new(), false))
}

impl Eyes {
    pub(crate) fn on_open(&mut self, order: &Order) -> Step {
        let came = self.go(&order.text)?;
        self.went(order, &order.text, came)
    }

    pub(crate) fn on_search(&mut self, order: &Order) -> Step {
        let wish = &*order.text;
        if tells(wish)
            && !self.permits(
                "There is something in this search that looks like a password or a number of yours. The search page would get it",
                "",
            )
        {
            self.check()?;
            return self.refuse("search: the user said no");
        }
        let Some(url) = search_url("google", wish.head(300)) else {
            return self.refuse("search: there is nothing to look for");
        };
        let came = self.visit(&url)?;
        self.went(order, &format!("\"{}\"", wish.head(80)), came)
    }

    fn went(&mut self, order: &Order, place: &str, (what, sure): Came) -> Step {
        let good = !what.is_empty();
        if good {
            self.did();
            self.patient = true;
            self.good += 1;
            self.kept = None;
            self.looked_up = self.looked_up || order.verb == "search";
        }
        let what = if good { &what } else { &self.why };
        let line = format!("{} {}: {what}", order.verb, place.head(120));
        self.tell(line, good);
        self.then(sure)
    }

    /// To an app, a window or a website.
    pub(crate) fn go(&mut self, name: &str) -> Done<Came> {
        if self.t.moved {
            let (win, rows) = self.look()?;
            self.turned(&win, &rows); // how this page looks when it is left
        }
        if let Some(bar) = SHELL.full(name.bare()) {
            self.why = "the taskbar did not come up".into();
            return self.taskbar(!bar.has(1));
        }
        if let Some(m) = re!(r"\[?link (\d+)\]?", "i").full(name.bare()) {
            let n: usize = m[1].parse().unwrap_or(0);
            // The page itself gave this address
            if let Some(url) = self
                .links
                .iter()
                .find(|one| one.0 == n)
                .map(|one| one.2.clone())
            {
                return self.visit(&url);
            }
            // Its number in the list was meant
            let row = n.checked_sub(1).and_then(|n| self.t.listing.get(n));
            if let Some(url) = row.and_then(|row| self.leads(&self.t.win, row)) {
                return self.visit(&url);
            }
        }
        if let Some(came) = self.across(name)? {
            return Ok(came);
        }
        let url = self.address(name);
        self.why = "that did not work".into();
        if url.is_empty() {
            let there = self.opened(name);
            if there != 0 && self.body().focus(there, 1.5)? {
                return sure("it is in front");
            }
            return self.start(&re!(r"\.exe$", "i").sub("", name));
        }
        let site = host(&url);
        if !(known_site(&site)
            || self.spoken(&site)
            || named(&site, &self.task)
            || self.sounds(&url)
            || self.wanted(&site)?)
        {
            self.why = "refused, that does not belong to the task".into();
            return nothing();
        }
        if self.is_open(&url, &site)? {
            return sure("it was open already, and is in front now");
        }
        self.visit(&url)
    }

    /// Start an app that is not open.
    fn start(&mut self, name: &str) -> Done<Came> {
        if name.casefold() == "notepad" && !NOTE.has(&self.task) {
            self.hands.page()?; // an empty one: the user's own notes are never typed into
            return sure("an empty page of it is in front");
        }
        let world = self.world();
        let apps = world.apps(true);
        if apps.resolve(name).is_none() {
            let closed = apps.closed_app(name);
            if closed.is_empty() {
                self.why = self.no_such(name);
                return nothing();
            }
            let what = format!("I would open {name}. It can change important things on this PC");
            if !self.permits(&what, "") {
                self.check()?;
                self.why = "the user said no".into();
                return nothing();
            }
            world.allow(name);
            self.opened_up.push(format!("app:{name}"));
            if TERMINALS.has(&closed) {
                // The yes was for working in it. A window that is still closed to it would not even be found
                self.permit_all(xenode_screen::windows::SHELLS[0]);
            }
        }
        let out = self.body().run_open(name)?;
        self.check()?;
        if world.apps(true).is_allowed(name) {
            let front = world.foreground();
            if !world.liftable(front.as_ref()).is_empty()
                && let Some(front) = front
            {
                self.permit(&front.exe); // the yes was for this window
            }
        }
        match out.status {
            "done" => sure("it is in front"),
            "unverified" => Ok(("it was started. Look whether it is there".into(), false)),
            _ => {
                self.why = format!("that did not work. {}", out.summary)
                    .bare()
                    .to_owned();
                nothing()
            }
        }
    }

    /// Why nothing of this name can be opened.
    fn no_such(&self, name: &str) -> String {
        let other = re!(r"\d|other|different|second|next", "i").has(name);
        let plain =
            re!(r"(?i)\s*(?:\d|the other(?: one)?|other|another|different|second|next)\b\s*")
                .sub(" ", name);
        let plain = if plain.bare().is_empty() {
            name
        } else {
            plain.bare()
        };
        let one = self.body().open_windows().find(plain);
        match one.win {
            Some(win) if other && one.several.is_empty() && one.sure >= 0.8 => format!(
                "{} has only one window. When they want another one of it, they mean something inside of it: another chat, session or tab in its list. Look for that in the list of this window, by what they called it before",
                self.name(&win)
            ),
            _ => "there is no app or window with that name. For a website, give its address".into(),
        }
    }

    /// To a window that is open: by the name of its app, by its number behind that, or by words of its title. None when none is meant.
    fn across(&mut self, name: &str) -> Done<Option<Came>> {
        if re!(r"://|\.[a-z]{2,}(?:/|$)", "i").has(name) || name.casefold().bare() == "notepad" {
            return Ok(None); // an address, or an empty page
        }
        let found = self.body().open_windows().find(name);
        if (found.how == How::Title || found.sure < 0.97 && found.how != How::Number)
            && (!self.address(name).is_empty() || self.world().apps(true).resolve(name).is_some())
        {
            return Ok(None); // a website or an app is called exactly like that
        }
        if let Some(one) = found.several.first() {
            let app = self.name(one);
            let all = self.body().open_windows();
            let all = all.numbered(&app, &found.several, self.t.win.hwnd);
            return Ok(Some((
                format!(
                    "{app} has {} windows: {all}. “open {app} 1” goes to the first one. When the right one is in front, write done",
                    found.several.len()
                ),
                false,
            )));
        }
        let Some(win) = found.win else {
            return Ok(None);
        };
        self.why = format!(
            "{} is open, but it does not come to the front",
            self.name(&win)
        );
        self.body().reach(&win).map(Some)
    }

    /// A window with this name that is open: one of the task first. 0 for none.
    pub(crate) fn opened(&self, name: &str) -> isize {
        let (world, plain) = (self.world(), name.casefold().bare().to_owned());
        let mine = self
            .been
            .iter()
            .rev()
            .find(|(known, hwnd)| known.casefold() == plain && world.state(*hwnd).exists);
        if let Some(one) = mine {
            return one.1;
        }
        app_windows(&*world, self.body().own)
            .into_iter()
            .find(|w| {
                [self.name(w).casefold(), w.title.casefold()].contains(&plain)
                    && world.protected(Some(w)).is_none()
            })
            .map_or(0, |w| w.hwnd)
    }

    // ---- websites

    /// The user named this site: “play chess” is a request for lichess.org as well.
    pub(crate) fn spoken(&self, site: &str) -> bool {
        let whole = re!("[^a-z0-9]").sub("", site.rpartition(".").0);
        let task = self.task.casefold();
        let mut words = re!(r"[^\W_]{3,}").all(&task);
        words.sort_by_key(|word| std::cmp::Reverse(word.size()));
        let stem = words
            .into_iter()
            .fold(whole.clone(), |stem, word| stem.replace(word, ""));
        stem != whole && (stem.size() < 4 || FORM.contains(&&*stem))
    }

    /// The start page of a site that is called nearly like what the user said: the ear writes “Cloudstar” and “Cloud Fair” for Cloudflare. There is
    /// nothing in such an address that it could tell anybody.
    fn sounds(&self, url: &str) -> bool {
        let Some(parts_) = Url::split(url) else {
            return false;
        };
        if !parts_.path.strip("/").is_empty()
            || !parts_.query.is_empty()
            || !parts_.fragment.is_empty()
        {
            return false;
        }
        let site = host(url);
        let mut names: Vec<String> = site
            .split('.')
            .map(|part| re!("[^a-z0-9]").sub("", part))
            .collect();
        names.pop();
        // The first one of several that are equally long
        let name = names
            .into_iter()
            .rev()
            .max_by_key(|one| one.size())
            .unwrap_or_default();
        if name.size() <= 4 {
            return false;
        }
        let words = parts(&self.words());
        (0..words.len()).any(|n| {
            (1..=3).any(|k| {
                let run = words[n..(n + k).min(words.len())].concat();
                run.head(2) == name.head(2)
                    && run.size().abs_diff(name.size()) < 4
                    && difflib::ratio(&run, &name) >= 0.7
            })
        })
    }

    /// The address of a website, "" when this is no website. It may tell its owner something, so behind the name of a site that is not one of the
    /// big ones there is only what the user said themselves.
    pub(crate) fn address(&self, name: &str) -> String {
        if FILE.has(name) && !name.contains('/') {
            return String::new();
        }
        let mut name = name.to_owned();
        if re!(r"https?://|(?:[\w-]+\.)+[a-z]{2,24}/", "i").starts(&name) {
            name = quote(&whole_address(&name), "%/:=&?~#+!$,;'@()*[]");
        }
        let Some((found, _)) = resolve_url(&name) else {
            return String::new();
        };
        let Some(address) = Url::split(&found) else {
            return found;
        };
        let rest = [&*address.path, &address.query, &address.fragment].join(" ");
        let rest = unquote_plus(&rest);
        let said: HashSet<String> = parts(&self.task)
            .into_iter()
            .chain(FORM.iter().map(|one| (*one).to_owned()))
            .collect();
        let odd = parts(&rest).into_iter().any(|word| {
            word.size() > 2
                && !said.contains(&word)
                && !said
                    .iter()
                    .any(|s| s.size() > 3 && (word.starts_with(s) || s.starts_with(&word)))
        });
        if tells(&rest) || odd && !known_site(&host(&found)) {
            return format!("https://{}/", address.netloc);
        }
        found
    }

    /// The browser that the user works with.
    fn browser(&self) -> String {
        let world = self.world();
        let mut all = world.top_windows();
        all.retain(|w| BROWSER_EXES.contains(&&*w.exe) && !w.title.is_empty());
        world
            .last_used(&all)
            .map_or("msedge.exe".into(), |win| win.exe)
    }

    /// The start page of a site is asked for, and the site is open in a tab: that one comes to the front, whatever page of the site it shows.
    fn is_open(&mut self, url: &str, site: &str) -> Done<bool> {
        let plain = url.rstrip("/");
        let known = SITES
            .iter()
            .map(|one| one.1)
            .find(|one| one.0.rstrip("/") == plain);
        if known.is_none() && !re!("https?://[^/?#]+/?").is(url) || self.anew() {
            return Ok(false);
        }
        let word = known.map_or("", |one| one.1[0]);
        let home = re!("https?://[^/]+/?").is(url);
        let hosts: Vec<(&str, String, &str)> = SITES
            .iter()
            .map(|one| (one.1.0, host(one.1.0), one.1.1[0]))
            .collect();
        let near: Vec<&str> = hosts
            .iter()
            .filter(|one| known.is_some_and(|known| known.0 != one.0) && one.1 == site)
            .map(|one| one.2)
            .collect();
        // “YouTube Music” is not “YouTube”
        let country = Re::of(&format!(r"\w{{1,3}}\.{}", escape(site)), "");
        let belongs =
            |at: &str| at == site || !hosts.iter().any(|one| one.1 == at) && country.is(at);
        let says =
            |title: &str, word: &str| Re::of(&format!(r"\b{}\b", escape(word)), "i").has(title);
        let fits = |tab: &Tab| {
            let (title, at) = (tab.label(), &*tab.host);
            let named = !word.is_empty() && says(title, word);
            if at.is_empty() {
                return named; // this browser does not tell the address: it is looked at once the tab is in front
            }
            if near.is_empty() {
                return belongs(at);
            }
            // Two sites at one address: Google is not Google Maps, but Google Maps has the word Google in it
            let other = home && near.iter().any(|one| says(title, one));
            belongs(at) && named && !other
        };
        let world = self.world();
        let mut open = world.windows_of(&self.browser());
        open.retain(|w| !w.title.is_empty());
        let (away, there): (Vec<Window>, Vec<Window>) = open
            .into_iter()
            .partition(|w| world.state(w.hwnd).minimised);
        // Of a window that is put away the tabs cannot be read. Only one of them is brought back for that: a new page would come up in it anyway
        let all = there
            .into_iter()
            .map(|w| (w, false))
            .chain(away.into_iter().take(1).map(|w| (w, true)));
        for (win, small) in all {
            if small && !self.body().focus(win.hwnd, 2.0)? {
                continue;
            }
            let Ok(tabs) = world.tabs(&win) else {
                continue;
            };
            let tabs: Vec<Tab> = tabs.into_iter().filter(fits).collect();
            // The one in front, else the one that was opened last
            let tab = tabs.iter().find(|one| one.active).or(tabs.last());
            let Some(tab) = tab else { continue };
            if !self.body().focus(win.hwnd, 2.0)? {
                continue;
            }
            if !tab.active {
                self.hands.expected = win.hwnd;
                let body = self.body().clone();
                let guard = || {
                    body.check()?;
                    body.guard(win.hwnd, true)
                };
                let chosen =
                    world.guarded(&guard, |guard| world.choose_tab(&win, tab, true, guard))?;
                if chosen != Ok(true) {
                    continue;
                }
            }
            let until = self.now() + 1.5;
            loop {
                // The address line follows the tab a moment later
                let shown = world.address(&win, false).unwrap_or_default();
                if belongs(&host(&whole_address(&shown))) {
                    return Ok(true);
                }
                if self.now() > until {
                    break;
                }
                self.check()?;
                self.sleep(0.08);
            }
        }
        Ok(false)
    }

    /// Go to another page in the same tab, as a person does it. Two tabs of one site would play or write at the same time.
    fn within(&mut self, win: &Window, url: &str) -> Done<bool> {
        let world = self.world();
        self.hands.guard(win.hwnd)?;
        self.hands.chord(CTRL, b'L' as u16)?;
        let until = self.now() + 1.2;
        while world.address(win, true).is_none() {
            self.check()?;
            if self.now() > until {
                return Ok(false);
            }
            self.sleep(0.05);
        }
        self.put(win, url, &[ENTER])?;
        self.hands.guard(win.hwnd)?;
        if world.address(win, true).is_none() {
            return Ok(false);
        }
        self.check()?;
        self.key(DELETE)?; // what the browser has added by itself
        self.check()?;
        self.key(ENTER)?;
        Ok(true)
    }

    /// Show a page: in this tab when it is on the same site, else in a new one. What comes is seen on the screen, so nobody waits for the last of
    /// it.
    pub(crate) fn visit(&mut self, url: &str) -> Done<Came> {
        let world = self.world();
        let (exe, before, site) = (self.browser(), world.foreground(), host(url));
        self.why = "that did not work. Windows could not open the browser".into();
        self.body().step(&format!("open {site}"));
        self.check()?;
        let here = before.clone().filter(|w| {
            w.exe == exe
                && w.hwnd == self.t.win.hwnd
                && at_home(&world.address(w, false).unwrap_or_default(), &site)
        });
        let gone = match here {
            Some(win) => self.within(&win, url)?,
            None => false,
        };
        if !gone && !self.body().open(&exe, url) {
            return nothing();
        }
        let old = before.map_or((0, String::new()), |w| (w.hwnd, w.title));
        let began = self.now();
        let (mut moved, mut called) = (false, false);
        loop {
            let gone = self.now() - began;
            if gone >= 10.0 {
                break;
            }
            self.check()?;
            let win = world.foreground();
            let front = win.filter(|w| w.exe == exe);
            if gone > 0.7 && !called && front.is_none() {
                let mut all = world.windows_of(&exe);
                all.retain(|w| !w.title.is_empty());
                if let Some(behind) = world.last_used(&all) {
                    called = true; // Windows does not always let it come forward by itself
                    self.body().focus(behind.hwnd, 1.0)?;
                }
            }
            if let Some(win) = front {
                moved = moved || (win.hwnd, &win.title) != (old.0, &old.1);
                let blank = re!(r"(?:new tab|untitled|about:blank)\b", "i");
                if (moved || gone > 2.0) && !win.title.is_empty() && !blank.starts(&win.title) {
                    let there = world.address(&win, false);
                    let home = there.as_ref().is_some_and(|one| at_home(one, &site));
                    // The last one: it led on to another address
                    if there.is_none() || home || gone > 4.0 {
                        let what = format!("the browser shows \"{}\"", win.title.head(80));
                        return Ok((what, home));
                    }
                }
            }
            self.sleep(0.08);
        }
        Ok((
            "the browser got the address, but does not show it yet".into(),
            false,
        ))
    }

    // ---- closing

    fn runner(&self) -> Runner {
        Runner::new(self.body(), 0)
    }

    pub(crate) fn on_close(&mut self) -> Step {
        let win = self.t.win.clone();
        let old = self.start_windows.contains(&win.hwnd);
        if old && !CLOSES.has(&self.task) && !self.wants("Close this window", None)? {
            return self.refuse(
                "close: refused, this window was open before the task and the user did not ask to close it",
            );
        }
        let words = re!(r"(?m)^You asked: .*$").sub("", &self.task);
        if old && !whole(&words, &win) && self.tabs_in(&win) {
            return self.on_tab(); // the words speak of what is in front, and never of the window with all its tabs
        }
        let gone = self.shut(&win)?;
        self.did();
        let tail = if gone {
            ""
        } else {
            ": it is still there, maybe it asks something"
        };
        self.tell(format!("close the window{tail}"), gone);
        crate::on_if(gone)
    }

    fn shut(&mut self, win: &Window) -> Done<bool> {
        let world = self.world();
        self.hands.guard(win.hwnd)?;
        self.body().step("close the window");
        world.close(win.hwnd);
        let there = || world.state(win.hwnd).there();
        let until = self.now() + 2.0;
        while there() && self.now() < until {
            self.check()?;
            let front = world.foreground();
            if front.is_some_and(|w| w.hwnd != win.hwnd && w.pid == win.pid) {
                return Ok(false); // it asks something first
            }
            self.sleep(0.05);
        }
        Ok(!there())
    }

    /// Whether closing means one tab: the window has several, or it is a browser, which would be gone with its last one.
    fn tabs_in(&self, win: &Window) -> bool {
        self.runner()
            .tabs_of(win)
            .is_none_or(|tabs| tabs.len() > 1 || tabs.len() == 1 && BROWSERS.contains(&&*win.exe))
    }

    /// Close the tab in front: one that came up during the task, or because the user wants it.
    pub(crate) fn on_tab(&mut self) -> Step {
        let win = self.t.win.clone();
        if !BROWSERS.contains(&&*win.exe)
            && self
                .runner()
                .tabs_of(&win)
                .is_some_and(|tabs| tabs.is_empty())
        {
            return self.refuse("close tab: this window has no tabs");
        }
        let first = self
            .first
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|one| one.0 == win.hwnd)
            .map_or(vec![], |one| one.1.clone());
        let now = self.tabs(&win);
        let front = now.iter().find(|one| one.1).map_or("", |one| &one.0);
        let old =
            now.len() <= first.len() || first.iter().any(|one| one.0.head(40) == front.head(40));
        if !CLOSES.has(&self.task) && old && !self.wants("Close this tab", None)? {
            return self.refuse(
                "close tab: refused, it was open before the task and the user did not ask to close it",
            );
        }
        let (good, said) = match self.runner().close_one(&win) {
            Ok(said) => said,
            Err(problem) => {
                self.check()?;
                (false, problem.told())
            }
        };
        if good {
            self.did();
            self.good += 1;
        }
        self.tell(format!("close tab: {said}"), good);
        Ok(Next::Again)
    }

    /// Only one tab of the browser stays.
    pub(crate) fn on_others(&mut self, order: &Order) -> Step {
        let win = self.t.win.clone();
        if !BROWSERS.contains(&&*win.exe) {
            return self.refuse("close other tabs: there is no browser in front");
        }
        let asked = re!(
            r"\b(?:clos\w*|shut|remov\w*|delet\w*|clear|only|keep|rid)\b|மட்டும்|தவிர|सिर्फ|केवल",
            "i"
        );
        if !asked.has(&self.task) && !self.wants("Close all other tabs", None)? {
            return self.refuse("close other tabs: refused, the user did not ask to close them");
        }
        let op = Op {
            kind: "close_others",
            target: "browser".into(),
            arg: order.text.low(),
            ..Op::default()
        };
        let (good, said) = match self.runner().browser(&op, &win) {
            Ok(said) => said,
            Err(problem) => {
                self.check()?;
                (false, problem.told())
            }
        };
        if good {
            self.did();
            self.good += 1;
            self.shutting = false;
            self.patient = true;
            self.kept = None;
            // That they are gone is what was wanted
            self.first
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .retain(|one| one.0 != win.hwnd);
        }
        self.tell(format!("close other tabs: {said}"), good);
        self.then(good)
    }

    /// Put a window away: the one in front, or an open one by its name, without going there.
    pub(crate) fn on_minimize(&mut self, order: &Order) -> Step {
        let name = &*order.text;
        let this = re!(r"(?:this|the|current|it|window|\s)+", "i");
        let win = if name.is_empty() || this.is(name) {
            Some(self.t.win.clone())
        } else {
            self.body().open_windows().to_put_away(name)
        };
        let Some(win) = win.filter(|w| w.hwnd != 0 && !BARS.contains(&&*w.cls)) else {
            return self.refuse(format!(
                "minimize {name}: there is no open window of that name that is not minimized already"
            ));
        };
        let gone = self.body().put_away(win.hwnd);
        if gone {
            self.did();
            self.good += 1;
            self.kept = None;
        }
        let what = if gone {
            "is minimized"
        } else {
            "is still there"
        };
        let line = format!("minimize {name}: {} {what}", self.name(&win));
        self.tell(line, gone);
        self.then(gone)
    }
}
