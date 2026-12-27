//! Windows itself. Here is the only place where a key is really pressed and the pointer really moves.

use crate::{
    input::{Event, OURS, Which},
    sound, startmenu,
    world::{At, Caret, Guard, Playing, Shot, Show, State, Tab, World},
};
use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::{
            Shutdown::LockWorkStation,
            Threading::{AttachThreadInput, GetCurrentThreadId},
        },
        UI::{Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, w},
};
use xenode_mind::{
    launcher::Apps,
    rows::{Rect, Row},
    veil::Veil,
    window::{Area, Window},
};
use xenode_py::Str;
use xenode_screen::{
    Seen, Unseen, browser,
    capture::{self, Capture},
    caret,
    form::{self, Form},
    glance,
    lens::{self, Lens},
    picture::{Box4, Grey, Picture},
    roll, tree,
    windows::{self as wins, handle},
};

/// What Windows gets for this. `code`: the number of the key at its place on the keyboard.
pub fn packed(events: &[Event], place: impl Fn(u16) -> u16) -> Vec<INPUT> {
    let key = |code: u16, scan: u16, flags: KEYBD_EVENT_FLAGS, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(code),
                wScan: scan,
                dwFlags: if up { flags | KEYEVENTF_KEYUP } else { flags },
                time: 0,
                dwExtraInfo: OURS,
            },
        },
    };
    let mouse = |dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data as u32,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OURS,
            },
        },
    };
    let one = |event: &Event| match *event {
        Event::Key { code, up, far } => {
            let flags = if far {
                KEYEVENTF_EXTENDEDKEY
            } else {
                KEYBD_EVENT_FLAGS(0)
            };
            key(code, place(code), flags, up)
        }
        Event::Letter { unit, up } => key(0, unit, KEYEVENTF_UNICODE, up),
        Event::Move { x, y } => {
            let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
            mouse(x, y, 0, flags)
        }
        Event::Button { which, up } => {
            let flags = match (which, up) {
                (Which::Left, false) => MOUSEEVENTF_LEFTDOWN,
                (Which::Left, true) => MOUSEEVENTF_LEFTUP,
                (Which::Right, false) => MOUSEEVENTF_RIGHTDOWN,
                (Which::Right, true) => MOUSEEVENTF_RIGHTUP,
                (Which::Middle, false) => MOUSEEVENTF_MIDDLEDOWN,
                (Which::Middle, true) => MOUSEEVENTF_MIDDLEUP,
            };
            mouse(0, 0, 0, flags)
        }
        Event::Wheel { notches, sideways } => {
            if sideways {
                mouse(0, 0, 120 * notches, MOUSEEVENTF_HWHEEL)
            } else {
                mouse(0, 0, -120 * notches, MOUSEEVENTF_WHEEL)
            }
        }
    };
    events.iter().map(one).collect()
}

/// Where a key lies on the keyboard.
fn place(code: u16) -> u16 {
    // SAFETY: a plain question.
    (unsafe { MapVirtualKeyW(code as u32, MAPVK_VK_TO_VSC) } & 0xFF) as u16
}

/// Windows, with real keys and a real pointer.
pub struct Real {
    began: Instant,
    /// Only look: nothing is pressed, moved, opened or closed. For tries that must not disturb anybody.
    harmless: bool,
    /// What is black in every picture.
    hidden: Mutex<Veil>,
}

impl Real {
    pub fn new() -> Real {
        wins::count_in_pixels();
        Real {
            began: Instant::now(),
            harmless: std::env::var_os("XENODE_HARMLESS").is_some(),
            hidden: Mutex::default(),
        }
    }

    fn hidden(&self) -> MutexGuard<'_, Veil> {
        self.hidden.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for Real {
    fn default() -> Real {
        Real::new()
    }
}

/// An app that hangs would keep the call waiting.
fn shown(hwnd: isize, how: SHOW_WINDOW_CMD) {
    // SAFETY: plain calls. A window that is gone is left alone by Windows.
    unsafe {
        _ = if wins::hangs(hwnd) {
            ShowWindowAsync(handle(hwnd), how)
        } else {
            ShowWindow(handle(hwnd), how)
        };
    }
}

fn thread_of(hwnd: isize) -> u32 {
    // SAFETY: a plain question.
    unsafe { GetWindowThreadProcessId(handle(hwnd), None) }
}

struct LocalReader;

fn picture(view: xenode_screen::dots::View<'_>) -> xenode_reading::Picture<'_> {
    let (dots, stride) = view.raw();
    xenode_reading::Picture::new(dots, view.wide, view.high, stride)
}

impl xenode_screen::reader::Reader for LocalReader {
    fn texts(
        &self,
        view: xenode_screen::dots::View,
        digits: bool,
    ) -> Result<Vec<(String, Box4)>, String> {
        Ok(xenode_reading::texts(picture(view), digits)?
            .into_iter()
            .map(|line| (line.text, line.place))
            .collect())
    }

    fn lines(
        &self,
        views: &[xenode_screen::dots::View],
        digits: bool,
    ) -> Result<Vec<String>, String> {
        let pictures: Vec<_> = views.iter().copied().map(picture).collect();
        Ok(xenode_reading::lines(&pictures, digits)?
            .into_iter()
            .map(|(text, _)| text)
            .collect())
    }
}

impl World for Real {
    fn reader(&self) -> Option<Arc<dyn xenode_screen::reader::Reader>> {
        xenode_reading::able().then(|| Arc::new(LocalReader) as _)
    }

    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    fn sleep(&self, seconds: f64) {
        if seconds > 0.0 {
            thread::sleep(Duration::from_secs_f64(seconds));
        } else {
            thread::yield_now();
        }
    }

    // ---- windows

    fn front(&self) -> isize {
        wins::front()
    }

    fn root(&self, hwnd: isize) -> isize {
        wins::root(hwnd)
    }

    fn root_owner(&self, hwnd: isize) -> isize {
        // SAFETY: a plain question.
        unsafe { GetAncestor(handle(hwnd), GA_ROOTOWNER) }.0 as isize
    }

    fn info(&self, hwnd: isize) -> Option<Window> {
        if hwnd == 0 { None } else { wins::info(hwnd) }
    }

    fn state(&self, hwnd: isize) -> State {
        // SAFETY: a plain question.
        let maximised = unsafe { IsZoomed(handle(hwnd)) }.as_bool();
        State {
            exists: hwnd != 0 && wins::exists(hwnd),
            visible: wins::is_visible(hwnd),
            minimised: wins::minimised(hwnd),
            maximised,
            cloaked: wins::cloaked(hwnd),
        }
    }

    fn top_windows(&self) -> Vec<Window> {
        wins::top_windows()
    }

    fn popups(&self, front: &Window) -> Vec<Window> {
        wins::popups(front)
    }

    fn asks_in(&self, hwnd: isize) -> isize {
        // SAFETY: a plain question.
        unsafe { GetWindow(handle(hwnd), GW_ENABLEDPOPUP) }.map_or(0, |one| one.0 as isize)
    }

    fn inner(&self, hwnd: isize) -> Option<Window> {
        // SAFETY: a plain question.
        let inner = unsafe {
            FindWindowExW(
                Some(handle(hwnd)),
                None,
                w!("Windows.UI.Core.CoreWindow"),
                PCWSTR::null(),
            )
        };
        inner.ok().and_then(|one| self.info(one.0 as isize))
    }

    fn shell(&self, class: &str) -> Option<Window> {
        // SAFETY: a plain question.
        let found = unsafe { FindWindowW(&HSTRING::from(class), PCWSTR::null()) };
        found.ok().and_then(|one| self.info(one.0 as isize))
    }

    fn window_at(&self, x: i32, y: i32) -> Option<Window> {
        wins::window_at(x, y)
    }

    fn part_of(&self, under: Option<&Window>, front: &Window) -> bool {
        wins::part_of(under, front)
    }

    fn hangs(&self, hwnd: isize) -> bool {
        wins::hangs(hwnd)
    }

    fn answers(&self, hwnd: isize) -> bool {
        wins::answers(hwnd)
    }

    fn is_tool(&self, hwnd: isize) -> bool {
        wins::is_tool(hwnd)
    }

    fn is_float(&self, w: &Window) -> bool {
        wins::is_float(Some(w))
    }

    fn floats(&self, front: &Window, own: u32) -> Vec<Window> {
        wins::floats(Some(front), own)
    }

    fn bare_frame(&self, hwnd: isize) -> bool {
        self.info(hwnd).is_some_and(|w| wins::bare_frame(&w))
    }

    fn elevated(&self, pid: u32) -> bool {
        wins::is_elevated(pid) == Some(true)
    }

    fn product(&self, pid: u32) -> String {
        wins::product(pid)
    }

    fn protected(&self, w: Option<&Window>) -> Option<String> {
        wins::protected_reason(w)
    }

    fn liftable(&self, w: Option<&Window>) -> String {
        wins::liftable(w).into()
    }

    fn permit(&self, exe: &str) {
        wins::permit(exe);
    }

    fn folder(&self, w: &Window) -> bool {
        wins::folder(Some(w))
    }

    fn shut_out(&self) -> bool {
        wins::shut_out()
    }

    fn shell_over(&self) -> bool {
        wins::shell_over()
    }

    fn dialog_folder(&self, front: &Window) -> String {
        wins::dialog_folder(front)
    }

    fn scale(&self, hwnd: isize) -> f64 {
        wins::scale(hwnd)
    }

    fn screen_of(&self, hwnd: isize) -> Area {
        wins::monitor_rect_for(hwnd)
    }

    fn taskbar(&self) -> (Option<Window>, u32, bool) {
        wins::taskbar()
    }

    fn raise(&self, hwnd: isize, again: u32) {
        if self.harmless {
            return;
        }
        let window = handle(hwnd);
        // SAFETY: plain calls. The input of the two threads belongs together only until the end of this.
        unsafe {
            if again == 0 {
                _ = SetForegroundWindow(window);
                _ = BringWindowToTop(window);
                return;
            }
            // Share the state of the keyboard with the window in front for this one call
            let (me, front) = (GetCurrentThreadId(), wins::front());
            let other = if front == 0 { 0 } else { thread_of(front) };
            let shared = other != 0 && other != me;
            if shared {
                _ = AttachThreadInput(me, other, true);
            }
            let small = wins::minimised(hwnd);
            _ = ShowWindow(window, if small { SW_RESTORE } else { SW_SHOW });
            _ = SetForegroundWindow(window);
            _ = BringWindowToTop(window);
            if shared {
                _ = AttachThreadInput(me, other, false);
            }
            if again > 1 && wins::front() != hwnd && wins::root(wins::front()) != hwnd {
                SwitchToThisWindow(window, true); // what Alt+Tab itself uses
            }
        }
    }

    fn show(&self, hwnd: isize, how: Show) {
        if self.harmless {
            return;
        }
        let how = match how {
            Show::Minimized => SW_MINIMIZE,
            Show::Maximized => SW_MAXIMIZE,
            Show::Restored => SW_RESTORE,
        };
        shown(hwnd, how);
    }

    fn close(&self, hwnd: isize) {
        if !self.harmless {
            // SAFETY: a plain message.
            unsafe { _ = PostMessageW(Some(handle(hwnd)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }

    fn place(&self, hwnd: isize, x: i32, y: i32, size: Option<(i32, i32)>) -> bool {
        let still = if size.is_none() {
            SWP_NOSIZE
        } else {
            SET_WINDOW_POS_FLAGS(0)
        };
        let (wide, high) = size.unwrap_or_default();
        let how = still | SWP_NOZORDER | SWP_NOACTIVATE;
        // SAFETY: a plain call.
        !self.harmless && unsafe { SetWindowPos(handle(hwnd), None, x, y, wide, high, how) }.is_ok()
    }

    fn open(&self, target: &str, args: &str) -> bool {
        if self.harmless {
            return false;
        }
        let (target, args) = (HSTRING::from(target), HSTRING::from(args));
        let args = if args.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(args.as_ptr())
        };
        // SAFETY: the texts live until the call is over.
        let told = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &target,
                args,
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        told.0 as isize > 32
    }

    fn lock(&self) {
        if !self.harmless {
            // SAFETY: a plain call.
            unsafe { _ = LockWorkStation() };
        }
    }

    fn apps(&self, wait: bool) -> Arc<Apps> {
        startmenu::apps(wait)
    }

    fn allow(&self, name: &str) {
        startmenu::allow(name);
    }

    // ---- what is in a window

    fn rows(&self, win: &Window, states: bool) -> Seen<Vec<Row>> {
        tree::on_screen(win, states)
    }

    fn links(&self, win: &Window) -> Seen<Vec<(String, String)>> {
        tree::links(win)
    }

    fn names(&self, win: &Window, kind: i32) -> Seen<Vec<String>> {
        tree::names(win, kind)
    }

    fn press(&self, win: &Window, kind: i32, title: &str, rect: Rect) -> Seen<bool> {
        if self.harmless {
            return Ok(false);
        }
        tree::press(win, kind, title, rect)
    }

    fn bring(&self, win: &Window, kind: i32, title: &str, rect: Rect) -> Seen<bool> {
        if self.harmless {
            return Ok(false);
        }
        tree::into_view(win, kind, title, rect)
    }

    fn at(&self, win: &Window, x: i32, y: i32) -> Seen<Option<Row>> {
        tree::at(win, x, y)
    }

    fn page_text(&self, win: &Window, most: usize) -> Seen<String> {
        tree::page_text(win, most as i32)
    }

    fn console(&self, win: &Window) -> Seen<Option<(Rect, String)>> {
        tree::console(win)
    }

    fn focused_text(&self, win: &Window) -> Seen<Option<(&'static str, String)>> {
        tree::focused_text(win)
    }

    fn focus_name(&self, win: &Window) -> Seen<(&'static str, String)> {
        tree::focus_name(win)
    }

    fn mark(&self, win: &Window, words: &str) -> Seen<bool> {
        if self.harmless {
            return Ok(false);
        }
        tree::mark(win, words)
    }

    fn caret(&self, win: &Window, size: Option<usize>) -> Seen<Caret> {
        caret::caret(win, size)
    }

    fn choose_words(&self, win: &Window, first: At, last: At) -> Seen<bool> {
        if self.harmless {
            return Ok(false);
        }
        caret::choose(win, first, last)
    }

    fn reveal(&self, win: &Window, words: &str) -> Seen<String> {
        if self.harmless {
            return Ok(String::new());
        }
        tree::reveal(win, words)
    }

    fn masks(&self, win: &Window) -> Seen<Vec<Rect>> {
        tree::masks(win)
    }

    fn sealed(&self, win: &Window) -> Seen<Vec<Row>> {
        tree::sealed(win)
    }

    fn scroll(
        &self,
        win: &Window,
        way: &str,
        amount: &str,
        guard: Guard,
    ) -> (Option<bool>, String) {
        if self.harmless {
            return (None, "no scrollable area".into());
        }
        // Settings and its like: the frame belongs to one program, and what is in it to another
        let inner = (win.exe == "applicationframehost.exe")
            .then(|| self.inner(win.hwnd))
            .flatten()
            .map(|one| one.pid);
        roll::scroll(win, inner, way, amount, guard)
    }

    fn tabs(&self, win: &Window) -> Seen<Vec<Tab>> {
        browser::tabs(win)
    }

    fn choose_tab(&self, win: &Window, tab: &Tab, by_host: bool, guard: Guard) -> Seen<bool> {
        if self.harmless {
            return Ok(false);
        }
        browser::choose_tab(win, tab, by_host, guard)
    }

    fn close_tabs(
        &self,
        win: &Window,
        gone: &mut dyn FnMut(&str) -> bool,
        guard: Guard,
    ) -> Seen<usize> {
        if self.harmless {
            return Ok(0);
        }
        tree::close_tabs(win, gone, guard)
    }

    fn address(&self, win: &Window, focused: bool) -> Option<String> {
        browser::address(win, focused)
    }

    // ---- signing in

    fn form(&self, win: &Window) -> Seen<Box<dyn Form + '_>> {
        if self.harmless {
            return Err(Unseen::new("only looking"));
        }
        form::open(win).map(|one| one as Box<dyn Form>)
    }

    fn enter_sealed(&self, win: &Window) -> Seen<bool> {
        if self.harmless {
            return Ok(false);
        }
        tree::enter_sealed(win)
    }

    fn program(&self, pid: u32) -> String {
        form::program(pid)
    }

    fn replaceable(&self, path: &str) -> bool {
        form::replaceable(path)
    }

    fn date(&self) -> f64 {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        since.unwrap_or_default().as_secs_f64()
    }

    // ---- pictures

    fn shot(&self, part: Box4, own: u32, sign_in: bool) -> Seen<Shot> {
        let mut camera = Capture {
            sign_in,
            veil: self.hidden().clone(),
            ..Capture::new(own)
        };
        let picture = camera.image(part)?;
        Ok(Shot {
            picture,
            covered: camera.covered,
        })
    }

    fn bare(&self, part: Box4) -> Seen<Picture> {
        capture::bare(part)
    }

    fn lens(self: Arc<Self>, part: Box4) -> Seen<Box<dyn Lens>> {
        Ok(Box::new(lens::Real::new(part)?))
    }

    fn veil(&self, veil: &Veil) {
        self.hidden().clone_from(veil);
    }

    fn glance(&self, part: Box4) -> Option<Grey> {
        glance::glance(part)
    }

    // ---- mouse and keyboard

    fn room(&self) -> [i32; 4] {
        wins::virtual_screen()
    }

    fn cursor(&self) -> (i32, i32) {
        wins::cursor()
    }

    fn send(&self, events: &[Event]) -> bool {
        if self.harmless {
            return false;
        }
        let all = packed(events, place);
        // SAFETY: Windows reads as many as there are, each of this size.
        let sent = unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
        sent as usize == all.len()
    }

    fn held(&self, code: u16) -> bool {
        // SAFETY: a plain question.
        (unsafe { GetAsyncKeyState(code as i32) }) < 0
    }

    fn key_of(&self, letter: char, hwnd: isize) -> Option<(u8, u8)> {
        let mut units = [0; 2];
        let [unit] = *letter.encode_utf16(&mut units) else {
            return None;
        };
        // SAFETY: plain questions.
        let found = unsafe { VkKeyScanExW(unit, GetKeyboardLayout(thread_of(hwnd))) };
        (found != -1).then_some((found as u8, (found >> 8) as u8))
    }

    fn caps_lock(&self) -> bool {
        // SAFETY: a plain question.
        (unsafe { GetKeyState(VK_CAPITAL.0 as i32) }) & 1 != 0
    }

    fn insert(&self, win: &Window, text: &str) -> bool {
        let mut now = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: Windows writes one structure of the size that it is told.
        _ = unsafe { GetGUIThreadInfo(thread_of(win.hwnd), &mut now) };
        let field = now.hwndFocus.0 as isize;
        if self.harmless
            || field == 0
            || !wins::class(field).low().contains("edit")
            || wins::pid_of(field) != win.pid
        {
            return false;
        }
        const REPLACE: u32 = 0xC2;
        let text = HSTRING::from(text.replace('\n', "\r\n"));
        let mut result = 0;
        // SAFETY: the text lives until the call is over. Windows brings it to the other program itself.
        let told = unsafe {
            SendMessageTimeoutW(
                HWND(field as _),
                REPLACE,
                WPARAM(1),
                LPARAM(text.as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                2000,
                Some(&mut result),
            )
        };
        told.0 != 0
    }

    // ---- sound

    fn loud(&self) -> bool {
        sound::loud()
    }

    fn volume(&self, change: &str) -> Result<String, String> {
        if self.harmless {
            return Err("No sound device".into());
        }
        sound::volume(change)
    }

    fn playing(&self) -> Seen<Vec<Playing>> {
        sound::playing().map_err(Unseen)
    }

    fn player(&self, action: &str) -> Result<String, String> {
        if self.harmless {
            return Err("Nothing is playing.".into());
        }
        sound::player(action)
    }
}
