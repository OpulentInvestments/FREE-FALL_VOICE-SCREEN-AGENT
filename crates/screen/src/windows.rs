//! The windows that are open: which there are, whose they are, where they lie, and which of them nobody may touch.

use std::{
    collections::{BTreeSet, HashMap},
    ffi::c_void,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        System::{StationsAndDesktops::*, Threading::*},
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            Shell::{ABM_GETSTATE, ABM_GETTASKBARPOS, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, HSTRING, PWSTR, w},
};
use xenode_mind::window::{Area, Window};
use xenode_py::re;

/// Everything here counts in physical pixels. To be called before there is any window.
pub fn count_in_pixels() {
    // SAFETY: a plain call. It fails when that was settled already, and then it is right as well.
    unsafe { _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// The handle of a window, as Windows wants it.
pub fn handle(hwnd: isize) -> HWND {
    HWND(hwnd as *mut c_void)
}

fn number(hwnd: HWND) -> isize {
    hwnd.0 as isize
}

pub fn title(hwnd: isize) -> String {
    // SAFETY: Windows writes at most as many letters as there is room for.
    unsafe {
        let many = GetWindowTextLengthW(handle(hwnd)).max(0) as usize;
        let mut letters = vec![0u16; many + 2];
        let written = GetWindowTextW(handle(hwnd), &mut letters).max(0) as usize;
        String::from_utf16_lossy(&letters[..written])
    }
}

pub fn class(hwnd: isize) -> String {
    let mut letters = [0u16; 256];
    // SAFETY: Windows writes at most as many letters as there is room for.
    let many = unsafe { GetClassNameW(handle(hwnd), &mut letters) }.max(0) as usize;
    String::from_utf16_lossy(&letters[..many])
}

pub fn pid_of(hwnd: isize) -> u32 {
    let mut pid = 0;
    // SAFETY: Windows writes one number.
    unsafe { GetWindowThreadProcessId(handle(hwnd), Some(&mut pid)) };
    pid
}

/// A handle that is closed when nobody needs it any more.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: it belongs to us.
        unsafe { _ = CloseHandle(self.0) };
    }
}

fn process(pid: u32) -> Option<Owned> {
    // SAFETY: a plain call. The handle is closed by `Owned`.
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .ok()
        .map(Owned)
}

/// The whole path of a program, or "".
pub fn image_of(pid: u32) -> String {
    let Some(process) = process(pid) else {
        return String::new();
    };
    let (mut letters, mut many) = ([0u16; 1024], 1024);
    // SAFETY: Windows writes at most `many` letters, and says how many there are.
    let done = unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(letters.as_mut_ptr()),
            &mut many,
        )
    };
    done.map_or(String::new(), |()| {
        String::from_utf16_lossy(&letters[..many as usize])
    })
}

/// The file of a program in small letters: "msedge.exe". "" when nobody may know it.
pub fn exe_of(pid: u32) -> String {
    let path = image_of(pid);
    path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
}

/// Whether the program runs as administrator: then no input gets there. None: nobody may know.
pub fn is_elevated(pid: u32) -> Option<bool> {
    let process = process(pid)?;
    let mut token = HANDLE::default();
    let (mut raised, mut many) = (TOKEN_ELEVATION::default(), 0);
    // SAFETY: Windows writes the token, and one structure of the size that it is told.
    unsafe {
        OpenProcessToken(process.0, TOKEN_QUERY, &mut token).ok()?;
        let token = Owned(token);
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some((&raw mut raised).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut many,
        )
        .ok()?;
    }
    Some(raised.TokenIsElevated != 0)
}

/// Windows shows it nowhere, although it counts as visible: an app that sleeps, or one on another desktop.
pub fn cloaked(hwnd: isize) -> bool {
    let mut value = 0i32;
    // SAFETY: Windows writes one number.
    unsafe {
        _ = DwmGetWindowAttribute(
            handle(hwnd),
            DWMWA_CLOAKED,
            (&raw mut value).cast(),
            size_of::<i32>() as u32,
        );
    }
    value != 0
}

fn area(r: RECT) -> Area {
    [r.left, r.top, r.right, r.bottom]
}

/// Where a window lies, as it is seen: without its invisible edge.
pub fn window_rect(hwnd: isize) -> Area {
    let mut r = RECT::default();
    // SAFETY: Windows writes one rectangle.
    unsafe {
        if DwmGetWindowAttribute(
            handle(hwnd),
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut r).cast(),
            size_of::<RECT>() as u32,
        )
        .is_err()
        {
            _ = GetWindowRect(handle(hwnd), &mut r);
        }
    }
    area(r)
}

pub fn info(hwnd: isize) -> Option<Window> {
    if hwnd == 0 {
        return None;
    }
    let pid = pid_of(hwnd);
    Some(Window {
        hwnd,
        title: title(hwnd),
        cls: class(hwnd),
        pid,
        exe: exe_of(pid),
        rect: window_rect(hwnd),
    })
}

fn each(then: &mut dyn FnMut(isize)) {
    unsafe extern "system" fn one(window: HWND, then: LPARAM) -> BOOL {
        // SAFETY: `then` is the address of what `each` was given, and that waits until this is over.
        unsafe { (*(then.0 as *mut &mut dyn FnMut(isize)))(window.0 as isize) };
        true.into()
    }
    let mut then = then;
    // SAFETY: Windows calls `one` with the address of `then` while this call lasts, and never afterwards.
    unsafe { _ = EnumWindows(Some(one), LPARAM(&raw mut then as isize)) };
}

fn children(of: isize, then: &mut dyn FnMut(isize)) {
    unsafe extern "system" fn one(window: HWND, then: LPARAM) -> BOOL {
        // SAFETY: as above.
        unsafe { (*(then.0 as *mut &mut dyn FnMut(isize)))(window.0 as isize) };
        true.into()
    }
    let mut then = then;
    // SAFETY: as above.
    unsafe {
        _ = EnumChildWindows(Some(handle(of)), Some(one), LPARAM(&raw mut then as isize));
    }
}

pub fn is_visible(hwnd: isize) -> bool {
    // SAFETY: a plain question.
    unsafe { IsWindowVisible(handle(hwnd)) }.as_bool()
}

pub fn exists(hwnd: isize) -> bool {
    // SAFETY: a plain question.
    hwnd != 0 && unsafe { IsWindow(Some(handle(hwnd))) }.as_bool()
}

/// The window that a window belongs to, or 0.
pub fn owner(hwnd: isize) -> isize {
    // SAFETY: a plain question.
    unsafe { GetWindow(handle(hwnd), GW_OWNER) }.map_or(0, number)
}

pub fn root(hwnd: isize) -> isize {
    // SAFETY: a plain question.
    number(unsafe { GetAncestor(handle(hwnd), GA_ROOT) })
}

pub fn minimised(hwnd: isize) -> bool {
    // SAFETY: a plain question.
    unsafe { IsIconic(handle(hwnd)) }.as_bool()
}

fn style(hwnd: isize) -> u32 {
    // SAFETY: a plain question.
    unsafe { GetWindowLongW(handle(hwnd), GWL_STYLE) as u32 }
}

fn more_style(hwnd: isize) -> u32 {
    // SAFETY: a plain question.
    unsafe { GetWindowLongW(handle(hwnd), GWL_EXSTYLE) as u32 }
}

pub fn width(r: Area) -> i32 {
    r[2] - r[0]
}

pub fn height(r: Area) -> i32 {
    r[3] - r[1]
}

/// Visible windows with a title that belong to nobody, the one in front first.
pub fn top_windows() -> Vec<Window> {
    let mut found = Vec::new();
    each(&mut |hwnd| {
        if !is_visible(hwnd) || cloaked(hwnd) || owner(hwnd) != 0 || title(hwnd).is_empty() {
            return;
        }
        if let Some(w) = info(hwnd)
            && (minimised(hwnd) || width(w.rect) > 40 && height(w.rect) > 40)
        {
            found.push(w);
        }
    });
    found
}

/// The window that has the keyboard, as Windows tells it. 0 for none.
pub fn front() -> isize {
    // SAFETY: a plain question.
    number(unsafe { GetForegroundWindow() })
}

pub fn foreground() -> Option<Window> {
    let hwnd = front();
    if hwnd == 0 {
        return None;
    }
    let root = root(hwnd);
    info(if root != 0 { root } else { hwnd })
}

pub fn windows_of(exe: &str) -> Vec<Window> {
    let mut exe = exe.to_lowercase();
    if !exe.ends_with(".exe") {
        exe += ".exe";
    }
    top_windows().into_iter().filter(|w| w.exe == exe).collect()
}

/// A title that asks for a password or a payment.
pub fn asks_to_sign_in(title: &str) -> bool {
    re!(
        r"\b(sign[\s-]?in|log[\s-]?in|password|passcode|verify (it'?s|that it'?s) you|two[- ]step|2-?step|authenticat\w*|credential\w*|windows security|user account control|payment details|enter payment|card details|security dialog)\b",
        "i"
    )
    .has(title)
}

/// The window that a person means by the name of an app: the one in front, else the one that was used last. `all`: the one in front first.
/// Minimised windows and those for signing in are the last choice.
pub fn last_used(all: &[Window]) -> Option<&Window> {
    let front = front();
    all.iter().min_by_key(|w| {
        (
            w.hwnd != front,
            asks_to_sign_in(&w.title),
            minimised(w.hwnd),
        )
    })
}

pub fn monitor_rect_for(hwnd: isize) -> Area {
    // SAFETY: Windows writes one structure of the size that it is told.
    unsafe {
        let monitor = MonitorFromWindow(handle(hwnd), MONITOR_DEFAULTTONEAREST);
        let mut about = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        _ = GetMonitorInfoW(monitor, &mut about);
        area(about.rcMonitor)
    }
}

/// Whether both lie on the same screen.
pub fn same_monitor(a: isize, b: isize) -> bool {
    // SAFETY: plain questions.
    unsafe {
        MonitorFromWindow(handle(a), MONITOR_DEFAULTTONEAREST)
            == MonitorFromWindow(handle(b), MONITOR_DEFAULTTONEAREST)
    }
}

/// All screens together: left, top, width, height.
pub fn virtual_screen() -> [i32; 4] {
    // SAFETY: plain questions.
    unsafe {
        [
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        ]
    }
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    // SAFETY: Windows writes one point.
    unsafe { _ = GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// The taskbar, its edge of the screen (0 left, 1 top, 2 right, 3 bottom), and whether it hides itself.
pub fn taskbar() -> (Option<Window>, u32, bool) {
    let mut one = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        ..Default::default()
    };
    // SAFETY: Windows writes into the one structure.
    unsafe {
        let hides = SHAppBarMessage(ABM_GETSTATE, &mut one) as u32 & ABS_AUTOHIDE != 0;
        let edge = if SHAppBarMessage(ABM_GETTASKBARPOS, &mut one) != 0 {
            one.uEdge
        } else {
            3
        };
        let bar = FindWindowW(w!("Shell_TrayWnd"), None).ok();
        (bar.and_then(|one| info(number(one))), edge, hides)
    }
}

/// The folder that a dialog of Windows for opening or saving shows, "" without one. It stands behind “Address: ”.
pub fn dialog_folder(front: &Window) -> String {
    let mut found: Option<String> = None;
    let mut all = vec![front.clone()];
    all.extend(popups(front));
    for dialog in all.iter().filter(|w| w.cls == "#32770") {
        children(dialog.hwnd, &mut |hwnd| {
            if found.is_none() && class(hwnd) == "ToolbarWindow32" {
                let text = title(hwnd);
                found = text.split_once(": ").map(|(_, folder)| folder.to_owned());
            }
        });
    }
    found.map_or(String::new(), |path| {
        let path = path.trim_end_matches('\\');
        path.rsplit('\\').next().unwrap_or("").to_owned()
    })
}

/// Menus, lists and small windows that `front` has opened, the one in front first.
pub fn popups(front: &Window) -> Vec<Window> {
    let mut found = Vec::new();
    each(&mut |hwnd| {
        if hwnd == front.hwnd || !is_visible(hwnd) || pid_of(hwnd) != front.pid || cloaked(hwnd) {
            return;
        }
        let w = Window {
            hwnd,
            title: title(hwnd),
            cls: class(hwnd),
            pid: front.pid,
            exe: front.exe.clone(),
            rect: window_rect(hwnd),
        };
        if width(w.rect) > 20
            && height(w.rect) > 12
            && !w.cls.to_lowercase().contains("tooltip")
            && part_of(Some(&w), front)
        {
            found.push(w);
        }
    });
    found
}

const TITLE_BAR: u32 = WS_CAPTION.0;

/// The window at a point is `front`, or a menu or list that `front` has opened.
pub fn part_of(under: Option<&Window>, front: &Window) -> bool {
    let Some(under) = under else { return false };
    if under.hwnd == front.hwnd {
        return true;
    }
    if under.pid != front.pid {
        return false;
    }
    let owner = owner(under.hwnd);
    if owner != 0 {
        let root = root(owner);
        return (if root != 0 { root } else { owner }) == front.hwnd;
    }
    let style = style(under.hwnd);
    // One without a title bar that has come up
    style & WS_POPUP.0 != 0 && style & TITLE_BAR != TITLE_BAR && under.title.is_empty()
}

/// A window without a title bar. A dialog has one, a film in a little window has none.
pub fn bare_frame(w: &Window) -> bool {
    style(w.hwnd) & TITLE_BAR != TITLE_BAR
}

/// A palette or a panel that the taskbar does not show either.
pub fn is_tool(hwnd: isize) -> bool {
    let style = more_style(hwnd);
    style & WS_EX_TOOLWINDOW.0 != 0 && style & WS_EX_APPWINDOW.0 == 0
}

fn on_top(hwnd: isize) -> bool {
    more_style(hwnd) & WS_EX_TOPMOST.0 != 0
}

fn size(r: Area) -> f64 {
    width(r) as f64 * height(r) as f64
}

/// The small windows that stay on top of `front`, the one in front first: a film in its own little window, a call, a timer. They belong to
/// nobody's work and lie over it. `own`: the process of the desk.
pub fn floats(front: Option<&Window>, own: u32) -> Vec<Window> {
    let Some(front) = front else {
        return Vec::new();
    };
    let [l, t, r, b] = monitor_rect_for(front.hwnd);
    let room = size([l, t, r, b]).max(1.0);
    top_windows()
        .into_iter()
        .filter(|w| {
            w.hwnd != front.hwnd
                && w.pid != own
                && !minimised(w.hwnd)
                && on_top(w.hwnd)
                && size(w.rect) < 0.3 * room
                && w.rect[2].min(r) - w.rect[0].max(l) > 20
                && w.rect[3].min(b) - w.rect[1].max(t) > 20
        })
        .collect()
}

/// Whether this window is such a small one that stays on top.
pub fn is_float(w: Option<&Window>) -> bool {
    w.is_some_and(|w| {
        on_top(w.hwnd) && size(w.rect) < 0.3 * size(monitor_rect_for(w.hwnd)).max(1.0)
    })
}

pub fn window_at(x: i32, y: i32) -> Option<Window> {
    // SAFETY: a plain question.
    let hwnd = number(unsafe { WindowFromPoint(POINT { x, y }) });
    if hwnd == 0 {
        return None;
    }
    let root = root(hwnd);
    info(if root != 0 { root } else { hwnd })
}

/// The desktop that gets the input: "Default", or "Winlogon" while Windows asks for a password or the PC is locked.
pub fn input_desktop() -> String {
    let mut letters = [0u16; 256];
    // SAFETY: Windows writes at most as many bytes as it is told that there are. The desktop is closed again.
    unsafe {
        let Ok(desktop) = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS)
        else {
            return "Winlogon".into(); // nobody may open it: the safe desktop is there
        };
        let mut many = 0;
        _ = GetUserObjectInformationW(
            HANDLE(desktop.0),
            UOI_NAME,
            Some(letters.as_mut_ptr().cast()),
            size_of_val(&letters) as u32,
            Some(&mut many),
        );
        _ = CloseDesktop(desktop);
    }
    let end = letters.iter().position(|one| *one == 0).unwrap_or(256);
    match String::from_utf16_lossy(&letters[..end]) {
        name if name.is_empty() => "Default".into(),
        name => name,
    }
}

/// Whether nobody may do anything at the moment, because Windows itself asks for something.
pub fn shut_out() -> bool {
    !input_desktop().eq_ignore_ascii_case("default")
}

/// The text of fields that are windows of their own, as in the old editor.
pub fn window_text_deep(hwnd: isize, most: usize) -> String {
    let mut out = Vec::new();
    children(hwnd, &mut |child| {
        // One for a password is not even asked. Windows would not tell another program what is in it anyway
        if !class(child).to_lowercase().contains("edit") || style(child) & ES_PASSWORD as u32 != 0 {
            return;
        }
        let mut many = 0;
        // SAFETY: the letters live until the calls are over, and the app is told how many there is room for.
        unsafe {
            SendMessageTimeoutW(
                handle(child),
                WM_GETTEXTLENGTH,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                500,
                Some(&mut many),
            );
            let room = many.min(most) + 1;
            let mut letters = vec![0u16; room + 1];
            let mut done = 0;
            SendMessageTimeoutW(
                handle(child),
                WM_GETTEXT,
                WPARAM(room),
                LPARAM(letters.as_mut_ptr() as isize),
                SMTO_ABORTIFHUNG,
                500,
                Some(&mut done),
            );
            let end = letters.iter().position(|one| *one == 0).unwrap_or(room);
            if end > 0 {
                out.push(String::from_utf16_lossy(&letters[..end]));
            }
        }
    });
    out.join("\n")
}

// ---- what the maker calls a program

/// Such a program shows the apps of others, and its own name says nothing about them.
fn hosts_others(name: &str) -> bool {
    re!(
        r"^(?:electron|java\b.*|openjdk.*|python.*|application frame host|microsoft windows.*|windows explorer|setup.*|installer|.* host(?: process)?)$",
        "i"
    )
    .has(name)
}

fn told_by(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: Windows points into `data`, which lives until this is over, and says how many letters there are.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;
        let ask = |what: &str| {
            let (mut at, mut long) = (std::ptr::null_mut::<c_void>(), 0u32);
            VerQueryValueW(
                data.as_ptr().cast(),
                &HSTRING::from(what),
                &mut at,
                &mut long,
            )
            .as_bool()
            .then_some((at, long))
        };
        let (at, long) = ask(r"\VarFileInfo\Translation")?;
        if long < 4 {
            return None;
        }
        let [language, code] = std::ptr::read_unaligned(at.cast::<[u16; 2]>());
        for field in ["FileDescription", "ProductName"] {
            let Some((at, long)) = ask(&format!(
                r"\StringFileInfo\{language:04x}{code:04x}\{field}"
            )) else {
                continue;
            };
            if long == 0 {
                continue;
            }
            let letters = std::slice::from_raw_parts(at.cast::<u16>(), long as usize);
            let end = letters
                .iter()
                .position(|one| *one == 0)
                .unwrap_or(letters.len());
            let text = String::from_utf16_lossy(&letters[..end]);
            let name = re!(r"\s*(?:[®™©]|\((?:R|TM|C)\)|\.exe$)", "i").sub("", &text);
            let name = name.trim();
            if (2..40).contains(&name.chars().count()) && !hosts_others(name) {
                return Some(name.to_owned());
            }
        }
    }
    None
}

/// What the maker calls this program: “DaVinci Resolve” for resolve.exe. "" when it says nothing of use.
pub fn product(pid: u32) -> String {
    static KNOWN: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let path = image_of(pid);
    if path.is_empty() {
        return path;
    }
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_or_insert_with(HashMap::new);
    if let Some(name) = known.get(&path) {
        return name.clone();
    }
    let name = told_by(&path).unwrap_or_default();
    known.insert(path, name.clone());
    name
}

// ---- Windows itself

const OVERLAY: &[&str] = &[
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "TaskListThumbnailWnd",
    "ForegroundStaging",
];
const OVERLAY_EXES: &[&str] = &[
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "shellexperiencehost.exe",
];

/// Whether something of Windows itself lies over the windows and holds the keyboard: the task view, Start, the search, a list of the taskbar.
pub fn shell_over() -> bool {
    info(front()).is_some_and(|w| OVERLAY.contains(&&*w.cls) || OVERLAY_EXES.contains(&&*w.exe))
}

/// What belongs to the desktop itself. Everything else with a title bar is a window to work in.
pub const DESKTOP: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "Windows.UI.Core.CoreWindow",
    "ForegroundStaging",
    "MultitaskingViewFrame",
    "TaskListThumbnailWnd",
    "#32768",
];

/// A window of the Explorer that somebody works in: a folder, or one of its dialogs, such as “Replace or skip files” or “Extract all”. Not the
/// desktop or the taskbar.
pub fn folder(w: Option<&Window>) -> bool {
    w.is_some_and(|w| {
        w.exe == "explorer.exe"
            && !DESKTOP.contains(&&*w.cls)
            && ([
                "CabinetWClass",
                "ExploreWClass",
                "#32770",
                "OperationStatusWindow",
            ]
            .contains(&&*w.cls)
                || !w.title.is_empty() && !bare_frame(w))
    })
}

// ---- where nothing may be done

/// What is typed there becomes a question to another AI: only when the task names the app.
pub const AI_CHATS: &[&str] = &["claude.exe", "chatgpt.exe"];

/// Whatever guards passwords or the safety of this PC. Nothing is ever done there.
pub const PROTECTED: &[&str] = &[
    "consent.exe",
    "credentialuibroker.exe",
    "logonui.exe",
    "lockapp.exe",
    "securityhealthsystray.exe",
    "securityhealthhost.exe",
    "windowsdefender.exe",
    "secedit.exe",
    "mmc.exe",
    "regedit.exe",
    "useraccountcontrolsettings.exe",
    "keepass.exe",
    "keepassxc.exe",
    "1password.exe",
    "bitwarden.exe",
];
const PROTECTED_CLASSES: &[&str] = &["Credential Dialog Xaml Host", "#32770 Credential"];
/// Command lines: the model never gets one without a yes.
pub const SHELLS: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "windowsterminal.exe",
    "wt.exe",
    "conhost.exe",
    "openconsole.exe",
    "wsl.exe",
    "bash.exe",
    "mintty.exe",
];
/// Windows lets no program work there, whatever anybody allows.
const UNREACHABLE: &[&str] = &["consent.exe", "logonui.exe", "lockapp.exe"];

/// Programs that the user has opened with a yes. It lasts until the app is closed.
static PERMITTED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub fn permit(exe: &str) {
    PERMITTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(exe.to_owned());
}

pub fn permitted(exe: &str) -> bool {
    PERMITTED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(exe)
}

fn guarded(w: &Window) -> bool {
    PROTECTED.contains(&&*w.exe) || PROTECTED_CLASSES.contains(&&*w.cls)
}

/// What the user should know before their yes opens this window. "" when it is open already, or when no yes can open it.
pub fn liftable(w: Option<&Window>) -> &'static str {
    let Some(w) = w else { return "" };
    let shell = SHELLS.contains(&&*w.exe);
    if permitted(&w.exe)
        || UNREACHABLE.contains(&&*w.exe)
        || !(shell || guarded(w))
        || is_elevated(w.pid) == Some(true)
    {
        return "";
    }
    if shell {
        "What is typed there runs on this PC"
    } else {
        "It guards passwords or the safety of this PC, and what stands there then goes to the AI"
    }
}

/// Why nothing may be done in this window. None when it may.
pub fn protected_reason(w: Option<&Window>) -> Option<String> {
    let w = w?;
    if !permitted(&w.exe) || UNREACHABLE.contains(&&*w.exe) {
        if guarded(w) {
            return Some(format!(
                "{} is a security or credential window; Freefall never operates it",
                w.app()
            ));
        }
        if SHELLS.contains(&&*w.exe) {
            return Some(format!(
                "{} is a command shell; Drive never types into shells",
                w.app()
            ));
        }
    }
    (is_elevated(w.pid) == Some(true)).then(|| {
        format!(
            "{} runs as administrator; Windows (UIPI) blocks input to it and Freefall will not bypass UAC",
            w.app()
        )
    })
}

// ---- apps that do not answer

/// Seconds that an app may be silent, as while it saves something big.
const HANGS: f64 = 30.0;

/// Whether the app reacts at all. Windows itself calls it “not responding” only after five seconds.
pub fn answers(hwnd: isize) -> bool {
    let mut out = 0;
    // SAFETY: a message without a meaning, and one number for the answer.
    unsafe {
        SetLastError(ERROR_SUCCESS);
        if SendMessageTimeoutW(
            handle(hwnd),
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            300,
            Some(&mut out),
        )
        .0 != 0
        {
            return true;
        }
        GetLastError() != ERROR_TIMEOUT && !IsHungAppWindow(handle(hwnd)).as_bool()
    }
}

pub fn hangs(hwnd: isize) -> bool {
    // SAFETY: a plain question.
    unsafe { IsHungAppWindow(handle(hwnd)) }.as_bool()
}

/// False when it still does not answer after half a minute. `told` is called once, when there is something to wait for.
pub fn wait_for_app(hwnd: isize, stopped: &dyn Fn() -> bool, told: &mut dyn FnMut()) -> bool {
    let mut since: Option<Instant> = None;
    while !answers(hwnd) {
        let began = *since.get_or_insert_with(|| {
            told();
            Instant::now()
        });
        if stopped() || began.elapsed().as_secs_f64() > HANGS {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Windows shows a picture of a silent app in a window of its own, and takes a moment to give the real one back
    let end = Instant::now() + Duration::from_secs(4);
    while since.is_some() && Instant::now() < end && !stopped() && class(front()) == "Ghost" {
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}
