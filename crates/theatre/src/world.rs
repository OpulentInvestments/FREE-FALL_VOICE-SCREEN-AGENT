//! The stage, as the hands see it.

use crate::{
    form::Controls,
    paint,
    shapes::Invented,
    stage::{Effect, Piece, Stage, Win},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};
use xenode_hands::{
    input::{Event, Which},
    world::{At, Caret, Guard, Playing, Shot, Show, State, Tab, World},
};
use xenode_mind::{
    launcher::Apps,
    rows::{BUTTON, CELL, COMBO, DOC, EDIT, Rect, Row, SPIN, TAB, role},
    veil::Veil,
    window::{Area, Window},
};
use xenode_py::Str;
use xenode_screen::{
    Seen, Unseen,
    capture::meet,
    dots::Dot,
    form::Form,
    glance::SMALL,
    lens::{Frame, Lens},
    picture::{Box4, Filter, Grey, Picture},
    reader::Reader,
    windows::{PROTECTED, SHELLS, asks_to_sign_in},
};

/// Is told what the user says, as soon as time has gone on.
pub type Hears = Box<dyn Fn(&str) + Send + Sync>;

pub struct Theatre {
    /// Since when time goes on by itself, as it really does.
    live: Option<Instant>,
    stage: Mutex<Stage>,
    hears: Mutex<Option<Hears>>,
    apps: Mutex<Arc<Apps>>,
    permitted: Mutex<BTreeSet<String>>,
    veil: Mutex<Veil>,
}

/// Seconds that a picture of the screen takes.
const TAKES: f64 = 0.02;

fn silent<T>() -> Seen<T> {
    Err(Unseen::new("no answer"))
}

/// What a control tells when it is asked for more than its name. `whole`: also what only the test knows about it.
fn shown(row: &Row, states: bool) -> Row {
    let mut out = Row {
        title: row.title.clone(),
        kind: row.kind,
        rect: row.rect,
        enabled: row.enabled,
        selected: row.selected,
        ..Row::default()
    };
    if states {
        out = Row {
            value: row.value.clone(),
            togglable: row.togglable || row.toggle.is_some(),
            toggle: row.toggle,
            focused: row.focused,
            expanded: row.expanded,
            readonly: row.readonly,
            help: row.help.clone(),
            id: row.id.clone(),
            ..out
        };
    } else if row.sealed {
        out.title = String::new();
        out.enabled = false;
    }
    out
}

/// The bars of a browser, as controls.
pub(crate) fn bars(win: &Win) -> Vec<Row> {
    let [l, t, r, b] = win.told.rect;
    let loading = win.told.title == "Untitled";
    let button = |title: &str, x: i32, id: &str| Row {
        title: title.into(),
        kind: BUTTON,
        rect: [l + x, t + 42, 34, 34],
        enabled: true,
        id: id.into(),
        ..Row::default()
    };
    let mut rows: Vec<Row> = win
        .tabs()
        .into_iter()
        .map(|tab| Row {
            title: tab.title,
            kind: TAB,
            rect: tab.rect,
            enabled: true,
            selected: tab.active,
            ..Row::default()
        })
        .collect();
    rows.push(button("Back", 10, "view_1000"));
    rows.push(if loading {
        button("Stop", 50, "view_1002")
    } else {
        button("Refresh", 50, "view_1002")
    });
    let url = win.told.tabs.iter().find(|tab| tab.active);
    rows.push(Row {
        title: "Address and search bar".into(),
        kind: EDIT,
        rect: [l + 100, t + 42, r - l - 200, 34],
        enabled: true,
        value: Some(match &win.bar {
            Some(text) => text.clone(),
            None => url.map_or(String::new(), |tab| tab.url.clone()),
        }),
        focused: win.bar.is_some(),
        ..Row::default()
    });
    rows.push(Row {
        title: win.told.title.clone(),
        kind: DOC,
        rect: [l, t + 84, r - l, b - t - 84],
        enabled: true,
        ..Row::default()
    });
    rows
}

/// Looks at a part of the stage again and again.
struct Looks {
    stage: Arc<Theatre>,
    part: Box4,
}

impl Lens for Looks {
    fn grab(&mut self) -> Seen<Rc<Frame>> {
        let seen = self.stage.bare(self.part)?;
        let dots: Vec<Dot> = seen.dots.iter().map(|[r, g, b]| [*b, *g, *r, 0]).collect();
        Ok(Rc::new(Frame::new(seen.wide, seen.high, dots)))
    }
}

impl Theatre {
    pub fn new(piece: Piece) -> Theatre {
        Theatre {
            live: None,
            apps: Mutex::new(Arc::new(Apps::new(piece.apps.clone()))),
            stage: Mutex::new(Stage::new(piece)),
            hears: Mutex::default(),
            permitted: Mutex::default(),
            veil: Mutex::default(),
        }
    }

    pub fn stage(&self) -> MutexGuard<'_, Stage> {
        self.stage.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A stage on which time goes on by itself.
    pub fn live(piece: Piece) -> Theatre {
        Theatre {
            live: Some(Instant::now()),
            ..Theatre::new(piece)
        }
    }

    pub fn listen(&self, hears: Hears) {
        *self.hears.lock().unwrap_or_else(PoisonError::into_inner) = Some(hears);
    }

    /// Write something down between the things that were done.
    pub fn write(&self, line: Value) {
        self.stage().write(line);
    }

    /// Everything that was done.
    pub fn log(&self) -> Vec<Value> {
        self.stage().log.clone()
    }

    pub(crate) fn with<T>(
        &self,
        win: &Window,
        ask: impl FnOnce(&Stage, &Win) -> Seen<T>,
    ) -> Seen<T> {
        let stage = self.stage();
        let Some(one) = stage.win(win.hwnd) else {
            return Err(Unseen::new("Window unavailable"));
        };
        if stage.clock < one.silent {
            return silent();
        }
        ask(&stage, one)
    }

    fn some<T: Default>(&self, hwnd: isize, ask: impl FnOnce(&Win) -> T) -> T {
        self.stage().win(hwnd).map(ask).unwrap_or_default()
    }

    /// The picture without the time that it takes.
    pub fn pictured(&self, part: Box4, own: u32, sign_in: bool) -> Seen<Shot> {
        let stage = self.stage();
        if stage.shut {
            return Err(Unseen::new("Secure desktop"));
        }
        let mut picture = paint::seen(&stage, part);
        let mut covered: Vec<Rect> = vec![];
        let veil = self.veil.lock().unwrap_or_else(PoisonError::into_inner);
        for win in stage.wins.iter().filter(|w| w.seen()) {
            let [l, t, r, b] = win.told.rect;
            if !meet(part, win.told.rect) || own != 0 && win.told.pid == own {
                continue;
            }
            if asks_to_sign_in(&win.told.title) && !sign_in {
                covered.push([l, t, r - l, b - t]);
            } else {
                let tells =
                    |row: &&Row| row.sealed || veil.covers(&row.title) || veil.covers(row.value());
                let secret = win.page.rows.iter().filter(tells);
                covered.extend(secret.map(|row| row.rect));
            }
        }
        let [l, t, ..] = part;
        for [x, y, w, h] in &covered {
            picture.fill([x - l - 4, y - t - 4, x - l + w + 4, y - t + h + 4], [0; 3]);
        }
        Ok(Shot { picture, covered })
    }

    pub fn shrunk(&self, part: Box4, wide: usize, high: usize) -> xenode_screen::picture::Picture {
        paint::shrunk(&self.stage(), part, wide, high)
    }
}

impl World for Theatre {
    fn now(&self) -> f64 {
        let mut stage = self.stage();
        if let Some(began) = self.live {
            let left = 100.0 + began.elapsed().as_secs_f64() - stage.clock;
            if left > 0.0 {
                stage.wait(left);
            }
        }
        stage.clock
    }

    fn sleep(&self, seconds: f64) {
        if self.live.is_some() {
            thread::sleep(Duration::from_secs_f64(seconds));
            self.now();
        } else {
            self.stage().wait(seconds);
        }
        let said = std::mem::take(&mut self.stage().voice);
        let hears = self.hears.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(hears) = &*hears {
            for words in said {
                hears(&words);
            }
        }
    }

    // ---- windows

    fn front(&self) -> isize {
        self.stage().front
    }

    fn root(&self, hwnd: isize) -> isize {
        hwnd
    }

    fn root_owner(&self, hwnd: isize) -> isize {
        let stage = self.stage();
        let mut at = hwnd;
        while let Some(owner) = stage.win(at).map(|w| w.told.owner).filter(|o| *o != 0) {
            at = owner;
        }
        at
    }

    fn info(&self, hwnd: isize) -> Option<Window> {
        self.stage().win(hwnd).map(Win::window)
    }

    fn state(&self, hwnd: isize) -> State {
        self.some(hwnd, |w| State {
            exists: true,
            visible: true,
            minimised: w.told.minimised,
            maximised: w.told.maximised,
            cloaked: w.told.cloaked,
        })
    }

    fn top_windows(&self) -> Vec<Window> {
        let stage = self.stage();
        let mine = stage
            .wins
            .iter()
            .filter(|w| !w.told.cloaked && w.told.owner == 0 && !w.told.title.is_empty());
        mine.map(Win::window).collect()
    }

    fn popups(&self, front: &Window) -> Vec<Window> {
        let stage = self.stage();
        let mine = stage
            .wins
            .iter()
            .filter(|w| w.seen() && w.told.owner == front.hwnd && w.told.pid == front.pid);
        mine.map(Win::window).collect()
    }

    fn asks_in(&self, hwnd: isize) -> isize {
        let stage = self.stage();
        let question = stage
            .wins
            .iter()
            .find(|w| w.told.owner == hwnd && !w.told.popup);
        question.map_or(0, |w| w.told.hwnd)
    }

    fn inner(&self, hwnd: isize) -> Option<Window> {
        self.some(hwnd, |w| w.told.inner.clone())
    }

    fn shell(&self, class: &str) -> Option<Window> {
        let stage = self.stage();
        let found = stage.wins.iter().find(|w| w.told.cls == class);
        found.map(Win::window)
    }

    fn window_at(&self, x: i32, y: i32) -> Option<Window> {
        self.stage().at(x, y).map(Win::window)
    }

    fn part_of(&self, under: Option<&Window>, front: &Window) -> bool {
        under.is_some_and(|w| {
            w.hwnd == front.hwnd
                || w.pid == front.pid && self.some(w.hwnd, |w| w.told.owner) == front.hwnd
        })
    }

    fn hangs(&self, hwnd: isize) -> bool {
        self.some(hwnd, |w| w.silent.is_infinite())
    }

    fn answers(&self, hwnd: isize) -> bool {
        let stage = self.stage();
        stage.win(hwnd).is_none_or(|w| stage.clock >= w.silent)
    }

    fn is_tool(&self, hwnd: isize) -> bool {
        self.some(hwnd, |w| w.told.tool)
    }

    fn is_float(&self, w: &Window) -> bool {
        self.some(w.hwnd, |w| w.told.float)
    }

    fn floats(&self, front: &Window, own: u32) -> Vec<Window> {
        let stage = self.stage();
        let mine = stage
            .wins
            .iter()
            .filter(|w| w.told.float && w.seen() && w.told.hwnd != front.hwnd && w.told.pid != own);
        mine.map(Win::window).collect()
    }

    fn bare_frame(&self, hwnd: isize) -> bool {
        self.some(hwnd, |w| w.told.bare)
    }

    fn elevated(&self, pid: u32) -> bool {
        self.stage()
            .wins
            .iter()
            .any(|w| w.told.pid == pid && w.told.elevated)
    }

    fn product(&self, pid: u32) -> String {
        let stage = self.stage();
        let mine = stage.wins.iter().find(|w| w.told.pid == pid);
        mine.map_or(String::new(), |w| w.told.product.clone())
    }

    fn protected(&self, w: Option<&Window>) -> Option<String> {
        let w = w?;
        let open = self
            .permitted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&w.exe);
        let name = w.app();
        if !open && PROTECTED.contains(&&*w.exe) {
            return Some(format!(
                "{name} is a security or credential window; Freefall never operates it"
            ));
        }
        if !open && SHELLS.contains(&&*w.exe) {
            return Some(format!(
                "{name} is a command shell; Drive never types into shells"
            ));
        }
        self.elevated(w.pid).then(|| {
            format!(
                "{name} runs as administrator; Windows (UIPI) blocks input to it and Freefall will not bypass UAC"
            )
        })
    }

    fn liftable(&self, w: Option<&Window>) -> String {
        let Some(w) = w.filter(|w| self.protected(Some(w)).is_some() && !self.elevated(w.pid))
        else {
            return String::new();
        };
        if SHELLS.contains(&&*w.exe) {
            "What is typed there runs on this PC"
        } else {
            "It guards passwords or the safety of this PC, and what stands there then goes to the AI"
        }
        .into()
    }

    fn permit(&self, exe: &str) {
        self.permitted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(exe.into());
    }

    fn folder(&self, w: &Window) -> bool {
        w.exe == "explorer.exe" && ["CabinetWClass", "#32770"].contains(&&*w.cls)
    }

    fn shut_out(&self) -> bool {
        self.stage().shut
    }

    fn shell_over(&self) -> bool {
        let front = self.front();
        self.info(front).is_some_and(|w| {
            ["XamlExplorerHostIslandWindow", "MultitaskingViewFrame"].contains(&&*w.cls)
                || ["searchhost.exe", "startmenuexperiencehost.exe"].contains(&&*w.exe)
        })
    }

    fn dialog_folder(&self, front: &Window) -> String {
        let stage = self.stage();
        let mine = |w: &&Win| {
            (w.told.hwnd == front.hwnd || w.told.owner == front.hwnd) && !w.told.folder.is_empty()
        };
        let found = stage.wins.iter().find(mine);
        found.map_or(String::new(), |w| w.told.folder.clone())
    }

    fn scale(&self, hwnd: isize) -> f64 {
        match self.some(hwnd, |w| w.told.scale) {
            0.0 => 1.0,
            scale => scale,
        }
    }

    fn screen_of(&self, _hwnd: isize) -> Area {
        self.stage().piece.screen
    }

    fn taskbar(&self) -> (Option<Window>, u32, bool) {
        let (edge, hides) = self.stage().piece.taskbar;
        (self.shell("Shell_TrayWnd"), edge, hides)
    }

    fn raise(&self, hwnd: isize, _again: u32) {
        let mut stage = self.stage();
        stage.write(json!(["raise", hwnd]));
        if stage.win(hwnd).is_some_and(|w| !w.told.stubborn) {
            stage.lift(hwnd);
        }
    }

    fn show(&self, hwnd: isize, how: Show) {
        let mut stage = self.stage();
        stage.write(json!(["show", hwnd, format!("{how:?}")]));
        let Some(win) = stage.win_mut(hwnd) else {
            return;
        };
        if win.told.stubborn && how == Show::Minimized {
            return;
        }
        match how {
            Show::Minimized => win.told.minimised = true,
            Show::Maximized => (win.told.maximised, win.told.minimised) = (true, false),
            Show::Restored if win.told.minimised => win.told.minimised = false,
            Show::Restored => win.told.maximised = false,
        }
        if how == Show::Minimized && stage.front == hwnd {
            let next = stage
                .wins
                .iter()
                .find(|w| w.seen() && !w.told.float)
                .map_or(0, |w| w.told.hwnd);
            stage.front = next;
        }
    }

    fn close(&self, hwnd: isize) {
        let mut stage = self.stage();
        stage.write(json!(["close", hwnd]));
        if !stage.told(&format!("close {hwnd}"), hwnd) {
            stage.happens(Effect::Gone(hwnd));
        }
    }

    fn place(&self, hwnd: isize, x: i32, y: i32, size: Option<(i32, i32)>) -> bool {
        let mut stage = self.stage();
        stage.write(json!(["place", hwnd, x, y, size]));
        let Some(win) = stage.win_mut(hwnd).filter(|w| !w.told.stubborn) else {
            return false;
        };
        let [l, t, r, b] = win.told.rect;
        let (wide, high) = size.unwrap_or((r - l, b - t));
        win.told.rect = [x, y, x + wide, y + high];
        true
    }

    fn open(&self, target: &str, args: &str) -> bool {
        let mut stage = self.stage();
        stage.write(json!(["open", target, args]));
        let whole = format!("open {target} {args}").trim().to_owned();
        if stage.told(&whole, 0) || stage.told(&format!("open {target}"), 0) {
            return true;
        }
        if let Some(url) = args.split(' ').next_back().filter(|a| a.contains("://")) {
            let browser = stage
                .wins
                .iter()
                .find(|w| w.browser() && w.told.exe == target)
                .map(|w| w.told.hwnd);
            if let Some(hwnd) = browser {
                stage.new_tab(hwnd, url);
                stage.lift(hwnd);
                return true;
            }
        }
        false
    }

    fn lock(&self) {
        self.write(json!(["lock"]));
    }

    fn apps(&self, _wait: bool) -> Arc<Apps> {
        self.apps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn allow(&self, name: &str) {
        let mut apps = self.apps.lock().unwrap_or_else(PoisonError::into_inner);
        let mut now = (**apps).clone();
        now.allow(name);
        *apps = Arc::new(now);
    }

    // ---- what is in a window

    fn rows(&self, win: &Window, states: bool) -> Seen<Vec<Row>> {
        if let Some(one) = self.stage().win_mut(win.hwnd)
            && one.told.stumbles > 0
        {
            one.told.stumbles -= 1;
            return Err(Unseen::new("no answer"));
        }
        self.with(win, |_, one| {
            let mut rows = if one.browser() { bars(one) } else { vec![] };
            rows.extend(one.page.rows.iter().cloned());
            Ok(rows
                .iter()
                .filter(|row| !(states && row.sealed) && row.rect[2] > 0 && row.rect[3] > 0)
                .map(|row| shown(row, states))
                .collect())
        })
    }

    fn links(&self, win: &Window) -> Seen<Vec<(String, String)>> {
        self.with(win, |_, one| Ok(one.page.links.clone()))
    }

    fn names(&self, win: &Window, kind: i32) -> Seen<Vec<String>> {
        self.with(win, |_, one| {
            let all = one.page.rows.iter().chain(&one.page.hidden);
            let mine = all.filter(|row| row.kind == kind && !row.title.is_empty());
            Ok(mine.map(|row| row.title.clone()).collect())
        })
    }

    fn press(&self, win: &Window, kind: i32, title: &str, rect: Rect) -> Seen<bool> {
        self.with(win, |_, _| Ok(()))?;
        let mut stage = self.stage();
        stage.write(json!(["press itself", win.hwnd, kind, title]));
        let there = stage.win(win.hwnd).is_some_and(|w| {
            let mut rows = w.page.rows.iter();
            rows.any(|row| row.kind == kind && row.title.squash() == title && row.enabled)
        });
        _ = rect;
        if there {
            stage.told(&format!("click {title}"), win.hwnd);
        }
        Ok(there)
    }

    fn bring(&self, win: &Window, kind: i32, title: &str, _rect: Rect) -> Seen<bool> {
        let mut stage = self.stage();
        stage.write(json!(["into view", win.hwnd, kind, title]));
        let Some(one) = stage.win_mut(win.hwnd) else {
            return Err(Unseen::new("Window unavailable"));
        };
        let at = one
            .page
            .hidden
            .iter()
            .position(|row| row.kind == kind && row.title == title);
        if let Some(at) = at {
            let row = one.page.hidden.remove(at);
            one.page.rows.push(row);
        }
        Ok(at.is_some())
    }

    fn at(&self, win: &Window, x: i32, y: i32) -> Seen<Option<Row>> {
        self.with(win, |_, one| {
            match &*one.told.vague {
                "none" => return Ok(None),
                "error" => return Err(Unseen::new("no answer")),
                _ => {}
            }
            let holds = |r: Rect| r[0] <= x && x < r[0] + r[2] && r[1] <= y && y < r[1] + r[3];
            let mut rows = if one.browser() { bars(one) } else { vec![] };
            rows.extend(one.page.rows.iter().cloned());
            rows.retain(|row| holds(row.rect));
            let small = rows
                .into_iter()
                .min_by_key(|row| (!row.top, row.rect[2] as i64 * row.rect[3] as i64));
            Ok(small.map(|row| Row {
                title: row.title,
                kind: row.kind,
                rect: row.rect,
                ..Row::default()
            }))
        })
    }

    fn page_text(&self, win: &Window, most: usize) -> Seen<String> {
        self.with(win, |_, one| {
            let text = if one.page.text.is_empty() {
                let said = one
                    .page
                    .rows
                    .iter()
                    .filter(|row| !row.sealed)
                    .map(|row| format!("{} {}", row.title, row.value()).trim().to_owned());
                said.collect::<Vec<_>>().join("\n")
            } else {
                one.page.text.clone()
            };
            Ok(text.head(most as isize).to_owned())
        })
    }

    fn console(&self, win: &Window) -> Seen<Option<(Rect, String)>> {
        self.with(win, |_, one| {
            let pane = one.page.rows.iter().find(|row| row.console);
            Ok(pane.map(|row| (row.rect, row.value().to_owned())))
        })
    }

    fn focused_text(&self, win: &Window) -> Seen<Option<(&'static str, String)>> {
        self.with(win, |stage, one| {
            if let Some(bar) = &one.bar {
                return Ok(Some(("AXTextField", bar.clone())));
            }
            let Some(row) = one.focused().map(|n| &one.page.rows[n]) else {
                return Ok(None);
            };
            let field = [EDIT, COMBO, DOC].contains(&row.kind) && !row.sealed && row.enabled;
            let text = match one.editing.get(&row.title) {
                Some(field) => field.shown(stage.clock),
                None => row.value(),
            };
            Ok(role(row.kind)
                .filter(|_| field)
                .map(|role| (role, text.to_owned())))
        })
    }

    fn focus_name(&self, win: &Window) -> Seen<(&'static str, String)> {
        self.with(win, |_, one| {
            if one.bar.is_some() {
                return Ok(("field", "Address and search bar".into()));
            }
            let Some(row) = one.focused().map(|n| &one.page.rows[n]) else {
                return Ok(("", String::new()));
            };
            Ok(match row.kind {
                _ if row.sealed => ("secret", String::new()),
                _ if row.console => ("line", "the command line".into()),
                EDIT | COMBO | DOC => ("field", row.title.squash()),
                CELL | SPIN => ("cell", row.title.squash()),
                _ => ("button", row.title.squash()),
            })
        })
    }

    fn mark(&self, win: &Window, words: &str) -> Seen<bool> {
        self.with(win, |_, _| Ok(()))?;
        let mut stage = self.stage();
        stage.write(json!(["mark", win.hwnd, words]));
        let clock = stage.clock;
        let Some(one) = stage.win_mut(win.hwnd) else {
            return silent();
        };
        let text = one
            .focused()
            .map(|n| one.page.rows[n].value().to_owned())
            .unwrap_or_default();
        let Some(at) = text.find(words).filter(|_| !words.is_empty()) else {
            return Ok(false);
        };
        let from = text[..at].chars().count();
        let to = from + words.chars().count();
        one.chosen = Some((from, to));
        if let Some(field) = one.editor() {
            field.select(clock, from, to);
        }
        Ok(true)
    }

    fn caret(&self, win: &Window, size: Option<usize>) -> Seen<Caret> {
        self.with(win, |stage, one| Ok(one.caret(stage.clock, size)))
    }

    fn choose_words(&self, win: &Window, first: At, last: At) -> Seen<bool> {
        self.with(win, |_, _| Ok(()))?;
        let mut stage = self.stage();
        stage.write(json!(["choose words", win.hwnd, first, last]));
        let clock = stage.clock;
        match stage.win_mut(win.hwnd) {
            Some(one) => one.choose_words(clock, first, last),
            None => silent(),
        }
    }

    fn reveal(&self, win: &Window, words: &str) -> Seen<String> {
        self.with(win, |_, _| Ok(()))?;
        let mut stage = self.stage();
        stage.write(json!(["reveal", win.hwnd, words]));
        let Some(one) = stage.win_mut(win.hwnd) else {
            return silent();
        };
        let want = words.to_lowercase();
        let fits = |row: &Row| row.title.to_lowercase().contains(&want);
        if let Some(row) = one.page.rows.iter().find(|row| fits(row)) {
            return Ok(row.title.clone());
        }
        let Some(at) = one.page.hidden.iter().position(fits) else {
            return Ok(String::new());
        };
        let row = one.page.hidden.remove(at);
        let title = row.title.clone();
        one.page.rows.push(row);
        Ok(title)
    }

    fn masks(&self, win: &Window) -> Seen<Vec<Rect>> {
        self.with(win, |_, one| {
            let secret = one.page.rows.iter().filter(|row| row.sealed);
            Ok(secret.map(|row| row.rect).collect())
        })
    }

    fn sealed(&self, win: &Window) -> Seen<Vec<Row>> {
        self.with(win, |_, one| {
            let secret = one.page.rows.iter().filter(|row| row.sealed);
            Ok(secret
                .map(|row| Row {
                    title: row.title.clone(),
                    kind: EDIT,
                    rect: row.rect,
                    enabled: row.enabled,
                    focused: row.focused,
                    value: Some(String::new()),
                    sealed: true,
                    filled: Some(!row.value().is_empty()),
                    ..Row::default()
                })
                .collect())
        })
    }

    fn scroll(
        &self,
        win: &Window,
        way: &str,
        amount: &str,
        guard: Guard,
    ) -> (Option<bool>, String) {
        let far = self.some(win.hwnd, |w| w.page.far);
        let Some(before) = far else {
            return (None, "no scrollable area".into());
        };
        if !guard() {
            return (None, "accessibility unavailable".into());
        }
        let step = match amount {
            "bit" => 3.0,
            "lot" => 60.0,
            _ => 20.0,
        };
        let down = way == "down";
        let after = match amount {
            "top" => 0.0,
            "bottom" => 100.0,
            _ => (before + if down { step } else { -step }).clamp(0.0, 100.0),
        };
        let mut stage = self.stage();
        stage.write(json!(["scroll", win.hwnd, way, amount]));
        if let Some(one) = stage.win_mut(win.hwnd) {
            one.page.far = Some(after);
        }
        stage.wait(0.06);
        if (after - before) * if down { 1.0 } else { -1.0 } > 0.01 {
            let said = format!("Scrolled {way} (verified, now {after:.0}% down).");
            return (Some(true), said);
        }
        let end = if down { "bottom." } else { "top." };
        (Some(true), format!("Already at the {end}"))
    }

    fn tabs(&self, win: &Window) -> Seen<Vec<Tab>> {
        self.with(win, |_, one| Ok(one.tabs()))
    }

    fn choose_tab(&self, win: &Window, tab: &Tab, by_host: bool, guard: Guard) -> Seen<bool> {
        let tabs = self.tabs(win)?;
        let same = |one: &Tab| {
            one.rect == tab.rect
                && if by_host {
                    one.host == tab.host && (!tab.host.is_empty() || one.title == tab.title)
                } else {
                    one.label() == tab.label()
                }
        };
        let Some(n) = tabs.iter().position(same) else {
            return Ok(false);
        };
        if !guard() {
            return Ok(false);
        }
        let mut stage = self.stage();
        stage.write(json!(["tab", win.hwnd, tab.label()]));
        stage.choose(win.hwnd, n);
        Ok(true)
    }

    fn close_tabs(
        &self,
        win: &Window,
        gone: &mut dyn FnMut(&str) -> bool,
        guard: Guard,
    ) -> Seen<usize> {
        let mut going: Vec<Tab> = self.tabs(win)?;
        going.retain(|tab| gone(&tab.title));
        let mut count = 0;
        for tab in going {
            if !guard() {
                return Err(Unseen::new("stopped"));
            }
            let mut stage = self.stage();
            stage.write(json!(["close tab", win.hwnd, tab.title]));
            if stage.told(&format!("close tab {}", tab.title), win.hwnd) {
                continue;
            }
            let at = stage
                .win(win.hwnd)
                .and_then(|w| w.told.tabs.iter().position(|t| t.title == tab.title));
            if let Some(at) = at {
                stage.shut_tab(win.hwnd, at);
                count += 1;
            }
        }
        Ok(count)
    }

    fn address(&self, win: &Window, focused: bool) -> Option<String> {
        let stage = self.stage();
        let one = stage.win(win.hwnd).filter(|w| w.browser())?;
        if stage.clock < one.silent || focused && one.bar.is_none() {
            return None;
        }
        let url = one.told.tabs.iter().find(|tab| tab.active);
        Some(match &one.bar {
            Some(text) => text.clone(),
            None if stage.clock < one.before.1 => one.before.0.clone(),
            None => url.map_or(String::new(), |tab| tab.url.clone()),
        })
    }

    // ---- signing in

    fn form(&self, win: &Window) -> Seen<Box<dyn Form + '_>> {
        let controls = Controls {
            stage: self,
            win: win.clone(),
        };
        controls.open()?;
        Ok(Box::new(controls))
    }

    fn enter_sealed(&self, win: &Window) -> Seen<bool> {
        let there = self.with(win, |_, one| {
            let rows = one.page.rows.iter().enumerate();
            let there = rows.filter(|(n, row)| {
                let away = one.page.ways.get(n).is_some_and(|way| way.away);
                row.sealed && row.enabled && !away && row.rect[2] > 0 && row.rect[3] > 0
            });
            Ok(there.map(|(n, _)| n).collect::<Vec<_>>())
        })?;
        let [n] = there[..] else { return Ok(false) };
        let mut stage = self.stage();
        stage.write(json!(["into sealed", win.hwnd]));
        if let Some(one) = stage.win_mut(win.hwnd)
            && one.page.ways.get(&n).is_none_or(|way| !way.deaf)
        {
            for (k, row) in one.page.rows.iter_mut().enumerate() {
                row.focused = k == n;
            }
            one.bar = None;
            one.chosen = None;
        }
        Ok(true)
    }

    fn program(&self, pid: u32) -> String {
        let stage = self.stage();
        let mine = stage.wins.iter().find(|w| w.told.pid == pid);
        mine.map_or(String::new(), |w| match &*w.told.path {
            "" => format!("C:\\Program Files\\App\\{}", w.told.exe),
            path => path.to_owned(),
        })
    }

    fn replaceable(&self, path: &str) -> bool {
        let loose: Vec<u32> = {
            let stage = self.stage();
            let all = stage.wins.iter().filter(|w| w.told.loose);
            all.map(|w| w.told.pid).collect()
        };
        loose.into_iter().any(|pid| self.program(pid) == path)
    }

    fn date(&self) -> f64 {
        1_800_000_000.0 + self.now()
    }

    // ---- pictures

    fn shot(&self, part: Box4, own: u32, sign_in: bool) -> Seen<Shot> {
        self.stage().wait(TAKES);
        self.pictured(part, own, sign_in)
    }

    fn bare(&self, part: Box4) -> Seen<Picture> {
        // A monitor shows sixty pictures in a second, and Windows gives out each of them once
        self.sleep(1.0 / 60.0);
        Ok(paint::seen(&self.stage(), part))
    }

    fn reader(&self) -> Option<Arc<dyn Reader>> {
        Some(Arc::new(Invented))
    }

    fn lens(self: Arc<Self>, part: Box4) -> Seen<Box<dyn Lens>> {
        Ok(Box::new(Looks { stage: self, part }))
    }

    fn veil(&self, veil: &Veil) {
        self.veil
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(veil);
    }

    fn glance(&self, part: Box4) -> Option<Grey> {
        let (wide, high) = (part[2] - part[0], part[3] - part[1]);
        if wide < 20 || high < 20 {
            return None;
        }
        let size = (
            wide.min(4 * SMALL.0 as i32) as usize,
            high.min(4 * SMALL.1 as i32) as usize,
        );
        let small = self.shrunk(part, size.0, size.1);
        Some(small.grey().resize(SMALL.0, SMALL.1, Filter::Box))
    }

    // ---- mouse and keyboard

    fn room(&self) -> [i32; 4] {
        let [l, t, r, b] = self.stage().piece.screen;
        [l, t, r - l, b - t]
    }

    fn cursor(&self) -> (i32, i32) {
        self.stage().cursor
    }

    fn send(&self, events: &[Event]) -> bool {
        let mut stage = self.stage();
        if stage.piece.refuses {
            return false;
        }
        stage.take(events);
        true
    }

    fn held(&self, code: u16) -> bool {
        let stage = self.stage();
        let button = match code {
            0x01 => Some(Which::Left),
            0x02 => Some(Which::Right),
            0x04 => Some(Which::Middle),
            _ => None,
        };
        match button {
            Some(which) => stage.down.is_some_and(|(down, _)| down == which),
            None => stage.held.contains(&code),
        }
    }

    fn key_of(&self, letter: char, _hwnd: isize) -> Option<(u8, u8)> {
        let big = letter.is_ascii_uppercase();
        match letter {
            'a'..='z' | 'A'..='Z' | '0'..='9' => {
                Some((letter.to_ascii_uppercase() as u8, u8::from(big)))
            }
            ' ' => Some((0x20, 0)),
            _ => None,
        }
    }

    fn caps_lock(&self) -> bool {
        false
    }

    fn insert(&self, win: &Window, text: &str) -> bool {
        let mut stage = self.stage();
        let classic = stage.win_mut(win.hwnd).is_some_and(|w| {
            let own = w.editor().is_some_and(|one| one.is_classic());
            own || w.told.exe == "notepad.exe" && w.focused().is_some()
        });
        if !classic || stage.front != win.hwnd {
            return false;
        }
        stage.write(json!(["insert", win.hwnd, text]));
        stage.insert(text);
        true
    }

    // ---- sound

    fn loud(&self) -> bool {
        self.stage()
            .playing
            .iter()
            .any(|one| one.state == "Playing")
    }

    fn volume(&self, change: &str) -> Result<String, String> {
        let mut stage = self.stage();
        stage.write(json!(["volume", change]));
        stage.volume = match change {
            "up" => stage.volume + 10,
            "down" => stage.volume - 10,
            "mute" => return Ok("Sound off.".into()),
            "unmute" => stage.volume,
            number => number.parse().unwrap_or(0),
        }
        .clamp(0, 100);
        Ok(format!("Volume {} percent.", stage.volume))
    }

    fn playing(&self) -> Seen<Vec<Playing>> {
        Ok(self.stage().playing.clone())
    }

    fn player(&self, action: &str) -> Result<String, String> {
        let mut stage = self.stage();
        stage.write(json!(["player", action]));
        let Some(one) = stage.playing.first_mut() else {
            return Err("Nothing is playing.".into());
        };
        let (state, said) = match action {
            "pause" => ("Paused", "Paused."),
            "play" => ("Playing", "Playing."),
            "next" => ("Playing", "Next one."),
            _ => ("Playing", "Previous one."),
        };
        state.clone_into(&mut one.state);
        Ok(said.into())
    }
}
