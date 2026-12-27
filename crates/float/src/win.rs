//! The stage that is Windows itself: windows without a frame over everything, that no picture of the screen shows.
//!
//! All of it belongs to one thread, the one that has made it. What the user does comes out of `Happened`, in its order.

use crate::{
    Input,
    entry::Key,
    overlay::SIZE,
    stage::{Front, Monitor, Piece, Shape, Stage, screen_at},
};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    ffi::c_void,
    rc::Rc,
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{
            DataExchange::*,
            LibraryLoader::GetModuleHandleW,
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
            Ole::CF_UNICODETEXT,
            Threading::*,
        },
        UI::{
            Controls::WM_MOUSELEAVE,
            HiDpi::*,
            Input::{Ime::*, KeyboardAndMouse::*},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, HSTRING, PCWSTR, Result, w},
};
use xenode_glass::{
    Area, Point, area, at,
    look::{self, Bloom, Mood},
    paint::{Canvas, Painter, Picture},
};

/// Windows is told to load its own pointers again.
const SPI_SETCURSORS: SYSTEM_PARAMETERS_INFO_ACTION = SYSTEM_PARAMETERS_INFO_ACTION(0x57);
/// Arrow, text, hand, wait, cross, arrow with a wheel, help.
const POINTERS: [u32; 7] = [32512, 32513, 32649, 32514, 32515, 32650, 32651];
const CLASS: PCWSTR = w!("XenodeFloat");

/// Something that happened to a window, or to all of them.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Input(Piece, Input),
    /// There are other screens now, or they have another size.
    Screens,
    /// Something was changed in the settings of Windows: the look, movement, the caret.
    Settings,
    /// It went with the mouse.
    Moved(Piece),
    /// Somebody wants it closed: Alt and F4, or the taskbar.
    Close(Piece),
}

/// Everything that has happened and was not dealt with yet, in its order.
#[derive(Clone, Default)]
pub struct Happened(Rc<RefCell<VecDeque<Event>>>);

impl Happened {
    pub fn take(&self) -> Vec<Event> {
        self.0.borrow_mut().drain(..).collect()
    }

    fn tell(&self, event: Event) {
        self.0.borrow_mut().push_back(event);
    }

    /// The same as before is not told twice.
    fn tell_once(&self, event: Event) {
        let mut all = self.0.borrow_mut();
        if !all.contains(&event) {
            all.push_back(event);
        }
    }
}

/// What the procedure of a window needs. It lives as long as the window.
struct Known {
    piece: Piece,
    happened: Happened,
    ratio: Cell<f64>,
    shape: Cell<Shape>,
    inside: Cell<bool>,
    /// The last click: when, where, and how many there were already.
    last: Cell<(u32, i32, i32, u32)>,
    /// The first half of a letter that needs two.
    half: Cell<u16>,
    /// It goes with the mouse, which holds it at this place, in pixels.
    grip: Cell<Option<(i32, i32)>>,
}

struct Window {
    handle: HWND,
    known: Box<Known>,
    area: Area,
    /// It is meant to be seen, and it is. It is shown only once it is painted.
    shown: bool,
    seen: bool,
    canvas: Option<Canvas>,
}

/// Which window belongs to which piece.
pub type Handles = Rc<RefCell<BTreeMap<Piece, HWND>>>;

pub struct Desktop {
    windows: BTreeMap<Piece, Window>,
    handles: Handles,
    happened: Happened,
    monitors: Vec<Monitor>,
    dressed: bool,
    /// For tests: the pointer of Windows is left alone, and windows may be in pictures.
    pub harmless: bool,
}

impl Desktop {
    pub fn new() -> Result<Desktop> {
        // SAFETY: plain calls. The class keeps nothing but the address of a function that is always there.
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: GetModuleHandleW(None)?.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(Error::from_win32());
            }
        }
        let mut desktop = Desktop {
            windows: BTreeMap::new(),
            handles: Handles::default(),
            happened: Happened::default(),
            monitors: Vec::new(),
            dressed: false,
            harmless: false,
        };
        desktop.look_at_screens();
        Ok(desktop)
    }

    /// Where to hear of what happens.
    pub fn happened(&self) -> Happened {
        self.happened.clone()
    }

    fn look_at_screens(&mut self) {
        let mut found: Vec<(bool, Monitor)> = Vec::new();
        // SAFETY: Windows calls `one_screen` with the address of `found` while this call lasts, and never afterwards.
        unsafe {
            _ = EnumDisplayMonitors(
                None,
                None,
                Some(one_screen),
                LPARAM(&raw mut found as isize),
            );
        }
        // The first one is the main screen
        found.sort_by_key(|one| !one.0);
        self.monitors = found.into_iter().map(|one| one.1).collect();
    }

    fn window(&mut self, piece: Piece) -> Option<&mut Window> {
        if !self.windows.contains_key(&piece) {
            let made = self.make(piece).ok()?;
            self.handles.borrow_mut().insert(piece, made.handle);
            self.windows.insert(piece, made);
        }
        self.windows.get_mut(&piece)
    }

    fn make(&self, piece: Piece) -> Result<Window> {
        let known = Box::new(Known {
            piece,
            happened: self.happened.clone(),
            ratio: Cell::new(1.0),
            shape: Cell::default(),
            inside: Cell::new(false),
            last: Cell::new((0, 0, 0, 0)),
            half: Cell::new(0),
            grip: Cell::new(None),
        });
        let mut style = WS_EX_LAYERED
            | if piece.ordinary() {
                WS_EX_APPWINDOW
            } else {
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW
            };
        if !piece.takes_keys() {
            style |= WS_EX_NOACTIVATE;
        }
        if piece.through() {
            style |= WS_EX_TRANSPARENT;
        }
        // SAFETY: `known` has a fixed address in its box, and is dropped only after the window is destroyed.
        unsafe {
            let handle = CreateWindowExW(
                style,
                CLASS,
                &HSTRING::from(piece.name()),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?;
            SetWindowLongPtrW(handle, GWLP_USERDATA, &raw const *known as isize);
            Ok(Window {
                handle,
                known,
                area: Area::default(),
                shown: false,
                seen: false,
                canvas: None,
            })
        }
    }

    fn screen_of(&self, r: Area) -> Monitor {
        let middle = at(r.x as f64 + r.w as f64 / 2.0, r.y as f64 + r.h as f64 / 2.0);
        screen_at(&self.monitors, middle)
    }

    /// The windows of all pieces that were shown so far, also later on. For tests.
    pub fn handles(&self) -> Handles {
        self.handles.clone()
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.undress(false);
        for window in self.windows.values() {
            // SAFETY: the window belongs to this thread, and forgets what it knows before that is dropped.
            unsafe {
                SetWindowLongPtrW(window.handle, GWLP_USERDATA, 0);
                _ = DestroyWindow(window.handle);
            }
        }
    }
}

unsafe extern "system" fn one_screen(
    handle: HMONITOR,
    _: HDC,
    _: *mut RECT,
    found: LPARAM,
) -> BOOL {
    // SAFETY: `found` is the list of `look_at_screens`, which waits until this is over.
    unsafe {
        let mut about = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(handle, &mut about).as_bool() {
            let (mut dpi, mut down) = (96, 96);
            _ = GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi, &mut down);
            let of = |r: RECT| [r.left, r.top, r.right, r.bottom];
            let list = &mut *(found.0 as *mut Vec<(bool, Monitor)>);
            list.push((
                about.dwFlags & MONITORINFOF_PRIMARY != 0,
                Monitor::new(of(about.rcMonitor), of(about.rcWork), dpi as f64 / 96.0),
            ));
        }
    }
    true.into()
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
) -> LRESULT {
    // SAFETY: the address was put there by `make` and is taken away before `Known` is dropped. All of it runs on one thread.
    unsafe {
        let known = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Known;
        if let Some(known) = known.as_ref()
            && let Some(answer) = known.take(window, message, wide, long)
        {
            return answer;
        }
        DefWindowProcW(window, message, wide, long)
    }
}

impl Known {
    fn tell(&self, what: Input) {
        self.happened.tell(Event::Input(self.piece, what));
    }

    fn point(&self, long: LPARAM) -> Point {
        let (x, y) = (long.0 as i16 as f64, (long.0 >> 16) as i16 as f64);
        at(x / self.ratio.get(), y / self.ratio.get())
    }

    fn cursor(&self) {
        let shape = match self.shape.get() {
            Shape::Arrow => IDC_ARROW,
            Shape::Hand => IDC_HAND,
            Shape::Text => IDC_IBEAM,
        };
        // SAFETY: these pointers belong to Windows and are always there.
        unsafe {
            if let Ok(one) = LoadCursorW(None, shape) {
                SetCursor(Some(one));
            }
        }
    }

    /// How many clicks one after the other this is.
    fn times(&self, long: LPARAM) -> u32 {
        let (x, y) = (long.0 as i16 as i32, (long.0 >> 16) as i16 as i32);
        // SAFETY: plain questions to Windows.
        let (now, most, wide, high) = unsafe {
            (
                GetMessageTime() as u32,
                GetDoubleClickTime(),
                GetSystemMetrics(SM_CXDOUBLECLK),
                GetSystemMetrics(SM_CYDOUBLECLK),
            )
        };
        let (then, a, b, times) = self.last.get();
        let near = (x - a).abs() <= wide / 2 && (y - b).abs() <= high / 2;
        let times = if near && now.wrapping_sub(then) <= most {
            times + 1
        } else {
            1
        };
        self.last.set((now, x, y, times));
        times
    }

    /// What a message means. None: Windows deals with it itself.
    unsafe fn take(
        &self,
        window: HWND,
        message: u32,
        wide: WPARAM,
        long: LPARAM,
    ) -> Option<LRESULT> {
        // SAFETY: this is called from the procedure of this window only, with what Windows has given to it.
        unsafe {
            let down = |key: VIRTUAL_KEY| GetKeyState(key.0 as i32) < 0;
            match message {
                WM_MOUSEMOVE if self.grip.get().is_some() => {
                    let (mut p, (x, y)) = (POINT::default(), self.grip.get().unwrap_or_default());
                    _ = GetCursorPos(&mut p);
                    let how = SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER;
                    _ = SetWindowPos(window, None, p.x - x, p.y - y, 0, 0, how);
                    self.happened.tell_once(Event::Moved(self.piece));
                }
                WM_CAPTURECHANGED => {
                    self.grip.set(None);
                    return None;
                }
                WM_MOUSEMOVE => {
                    if !self.inside.replace(true) {
                        _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: window,
                            dwHoverTime: 0,
                        });
                    }
                    self.tell(Input::Move(self.point(long)));
                }
                WM_MOUSELEAVE => {
                    self.inside.set(false);
                    self.tell(Input::Leave);
                }
                WM_LBUTTONDOWN => {
                    SetCapture(window);
                    self.tell(Input::Press {
                        at: self.point(long),
                        times: self.times(long),
                        shift: down(VK_SHIFT),
                    });
                }
                WM_LBUTTONUP => {
                    _ = ReleaseCapture();
                    self.tell(Input::Release(self.point(long)));
                }
                WM_MOUSEWHEEL => {
                    let mut p = POINT {
                        x: long.0 as i16 as i32,
                        y: (long.0 >> 16) as i16 as i32,
                    };
                    _ = ScreenToClient(window, &mut p);
                    let place = at(p.x as f64 / self.ratio.get(), p.y as f64 / self.ratio.get());
                    // As many lines as the user has chosen for one notch. Three are the usual number
                    let mut lines = 3u32;
                    let place_of = Some((&raw mut lines).cast());
                    _ = SystemParametersInfoW(
                        SPI_GETWHEELSCROLLLINES,
                        0,
                        place_of,
                        Default::default(),
                    );
                    let by = (wide.0 >> 16) as i16 as f64 / 120.0 * lines.min(30) as f64 / 3.0;
                    self.tell(Input::Wheel(place, by));
                }
                // A click never takes the keyboard away from the window in front. The field asks for it when it wants it
                WM_MOUSEACTIVATE if !self.piece.ordinary() => {
                    return Some(LRESULT(MA_NOACTIVATE as isize));
                }
                WM_SETCURSOR => {
                    self.cursor();
                    return Some(LRESULT(1));
                }
                WM_SETFOCUS => self.tell(Input::Focus(true)),
                WM_KILLFOCUS => self.tell(Input::Focus(false)),
                WM_KEYDOWN | WM_SYSKEYDOWN
                    if down(VK_CONTROL) && down(VK_MENU) && !down(VK_SHIFT) =>
                {
                    self.tell(Input::Shortcut(wide.0 as u32));
                    return None;
                }
                WM_KEYDOWN => {
                    let key = VIRTUAL_KEY(wide.0 as u16);
                    let ctrl = down(VK_CONTROL) && !down(VK_MENU);
                    let shift = down(VK_SHIFT);
                    let key = match key {
                        VK_LEFT => Key::Left,
                        VK_RIGHT => Key::Right,
                        VK_UP => Key::Up,
                        VK_DOWN => Key::Down,
                        VK_TAB => Key::Tab,
                        VK_PRIOR => Key::PageUp,
                        VK_NEXT => Key::PageDown,
                        VK_HOME => Key::Home,
                        VK_END => Key::End,
                        VK_DELETE => Key::Delete,
                        VK_BACK => Key::Back,
                        VK_RETURN => Key::Enter,
                        VK_ESCAPE => Key::Escape,
                        VK_INSERT if ctrl => Key::Letter('C'),
                        VK_INSERT if shift => Key::Letter('V'),
                        VIRTUAL_KEY(letter @ 0x41..=0x5a) if ctrl => {
                            Key::Letter(letter as u8 as char)
                        }
                        _ => return None,
                    };
                    self.tell(Input::Key { key, shift, ctrl });
                }
                WM_CHAR => {
                    let unit = wide.0 as u16;
                    let half = self.half.replace(0);
                    if (0xd800..0xdc00).contains(&unit) {
                        self.half.set(unit);
                    } else {
                        let units = if half == 0 {
                            vec![unit]
                        } else {
                            vec![half, unit]
                        };
                        let text = String::from_utf16_lossy(&units);
                        // Enter, Esc and Ctrl with a letter come as keys
                        if text.chars().all(|one| one >= ' ' && one != '\u{7f}') {
                            self.tell(Input::Text(text));
                        }
                    }
                }
                WM_IME_SETCONTEXT => {
                    // The letters that are being put together are painted here
                    let long = LPARAM(long.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize));
                    return Some(DefWindowProcW(window, message, wide, long));
                }
                WM_IME_STARTCOMPOSITION => {}
                WM_IME_COMPOSITION => {
                    let context = ImmGetContext(window);
                    let read = |what: IME_COMPOSITION_STRING| {
                        let many = ImmGetCompositionStringW(context, what, None, 0).max(0) as usize;
                        let mut units = vec![0u16; many / 2];
                        if many > 0 {
                            ImmGetCompositionStringW(
                                context,
                                what,
                                Some(units.as_mut_ptr().cast()),
                                many as u32,
                            );
                        }
                        String::from_utf16_lossy(&units)
                    };
                    if long.0 as u32 & GCS_RESULTSTR.0 != 0 {
                        self.tell(Input::Text(read(GCS_RESULTSTR)));
                    }
                    if long.0 as u32 & GCS_COMPSTR.0 != 0 {
                        self.tell(Input::Open(read(GCS_COMPSTR)));
                    } else if long.0 == 0 {
                        self.tell(Input::Open(String::new()));
                    }
                    _ = ImmReleaseContext(window, context);
                }
                WM_IME_ENDCOMPOSITION => self.tell(Input::Open(String::new())),
                WM_DISPLAYCHANGE | WM_DPICHANGED => self.happened.tell_once(Event::Screens),
                WM_SETTINGCHANGE => {
                    self.happened.tell_once(Event::Settings);
                    self.happened.tell_once(Event::Screens);
                    return None;
                }
                // Nobody closes the others from outside
                WM_CLOSE if self.piece.ordinary() => {
                    self.happened.tell_once(Event::Close(self.piece))
                }
                WM_CLOSE => {}
                _ => return None,
            }
        }
        Some(LRESULT(0))
    }
}

/// Windows keeps this window out of every picture of the screen. False when it does not want to.
pub fn protect(window: HWND) -> bool {
    // SAFETY: plain calls about a window of ours.
    unsafe {
        let mut now = 0;
        SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE).is_ok()
            && GetWindowDisplayAffinity(window, &mut now).is_ok()
            && now == WDA_EXCLUDEFROMCAPTURE.0
    }
}

impl Stage for Desktop {
    fn look_again(&mut self) {
        self.look_at_screens();
    }

    fn monitors(&self) -> Vec<Monitor> {
        self.monitors.clone()
    }

    fn pointer(&self) -> Point {
        let mut p = POINT::default();
        // SAFETY: Windows writes to `p`.
        unsafe { _ = GetCursorPos(&mut p) };
        crate::stage::logical(&self.monitors, p.x as f64, p.y as f64)
            .unwrap_or(at(p.x as f64, p.y as f64))
    }

    fn move_pointer(&mut self, x: i32, y: i32) {
        if !self.harmless {
            // SAFETY: a plain call.
            unsafe { _ = SetCursorPos(x, y) };
        }
    }

    fn dress(&mut self, ratio: f64) -> bool {
        if self.dressed || self.harmless {
            return self.dressed;
        }
        self.dressed = dressed(ratio).unwrap_or(false);
        self.dressed
    }

    fn undress(&mut self, always: bool) {
        if (self.dressed || always) && !self.harmless {
            undress();
            self.dressed = false;
        }
    }

    fn escape_is_down(&self) -> bool {
        // SAFETY: a plain question.
        unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 }
    }

    fn show(&mut self, piece: Piece) -> bool {
        let harmless = self.harmless;
        let Some(window) = self.window(piece) else {
            return false;
        };
        if window.shown {
            return true;
        }
        if !protect(window.handle) && !harmless {
            return false;
        }
        window.shown = true;
        true
    }

    fn hide(&mut self, piece: Piece) {
        if let Some(window) = self.windows.get_mut(&piece) {
            (window.shown, window.seen, window.canvas) = (false, false, None);
            window.known.inside.set(false);
            // SAFETY: the window is ours.
            unsafe { _ = ShowWindow(window.handle, SW_HIDE) };
        }
    }

    fn shown(&self, piece: Piece) -> bool {
        self.windows.get(&piece).is_some_and(|one| one.shown)
    }

    fn place(&mut self, piece: Piece, area: Area) {
        let screen = self.screen_of(area);
        let Some(window) = self.window(piece) else {
            return;
        };
        if window.area == area && window.known.ratio.get() == screen.ratio {
            return;
        }
        let same = (window.area.w, window.area.h) == (area.w, area.h)
            && window.known.ratio.get() == screen.ratio;
        window.area = area;
        window.known.ratio.set(screen.ratio);
        if !same {
            window.canvas = None; // it gets its new place together with its new picture
        } else if window.seen {
            let r = screen.pixels(area);
            // SAFETY: the window is ours.
            unsafe {
                _ = SetWindowPos(
                    window.handle,
                    None,
                    r.x,
                    r.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
        }
    }

    fn title(&mut self, piece: Piece, title: &str) {
        if let Some(window) = self.window(piece) {
            // SAFETY: the window is ours.
            unsafe { _ = SetWindowTextW(window.handle, &HSTRING::from(title)) };
        }
    }

    fn badge(&mut self, piece: Piece, set: &str) {
        let Some(handle) = self.window(piece).map(|one| one.handle) else {
            return;
        };
        for (which, side) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            // SAFETY: the window is ours. The icon that it had before is not used any more.
            unsafe {
                let Some(new) = icon(set, GetSystemMetrics(side)) else {
                    continue;
                };
                let (which, new) = (WPARAM(which as usize), LPARAM(new.0 as isize));
                let old = SendMessageW(handle, WM_SETICON, Some(which), Some(new));
                if old.0 != 0 {
                    _ = DestroyIcon(HICON(old.0 as *mut c_void));
                }
            }
        }
    }

    fn drag(&mut self, piece: Piece) {
        if let Some(window) = self.windows.get(&piece) {
            let (mut p, mut r) = (POINT::default(), RECT::default());
            // SAFETY: Windows writes to `p` and `r`.
            unsafe {
                _ = GetCursorPos(&mut p);
                _ = GetWindowRect(window.handle, &mut r);
            }
            window.known.grip.set(Some((p.x - r.left, p.y - r.top)));
        }
    }

    fn dragged(&mut self, piece: Piece) -> Area {
        let Some(window) = self.windows.get(&piece) else {
            return Area::default();
        };
        let mut r = RECT::default();
        // SAFETY: Windows writes to `r`.
        unsafe { _ = GetWindowRect(window.handle, &mut r) };
        // On which screen its middle is now
        let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let middle = crate::stage::logical(&self.monitors, x as f64, y as f64);
        let screen = middle.map_or(self.screen_of(window.area), |p| {
            screen_at(&self.monitors, p)
        });
        let corner =
            |value: i32, from: i32| ((value - from) as f64 / screen.ratio).round() as i32 + from;
        let Some(window) = self.windows.get_mut(&piece) else {
            return Area::default();
        };
        window.area.x = corner(r.left, screen.area.x);
        window.area.y = corner(r.top, screen.area.y);
        if window.known.ratio.replace(screen.ratio) != screen.ratio {
            window.canvas = None;
        }
        window.area
    }

    fn ratio(&self, piece: Piece) -> f64 {
        self.windows
            .get(&piece)
            .map_or(1.0, |one| one.known.ratio.get())
    }

    fn raise(&mut self, piece: Piece) {
        if let Some(window) = self.windows.get(&piece) {
            let before = if piece.ordinary() {
                HWND_TOP
            } else {
                HWND_TOPMOST
            };
            // SAFETY: the window is ours.
            unsafe {
                _ = SetWindowPos(
                    window.handle,
                    Some(before),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    fn paint(&mut self, piece: Piece, part: Area, draw: &mut dyn FnMut(&mut Painter)) {
        let Some(window) = self.windows.get(&piece) else {
            return;
        };
        let (screen, ratio) = (self.screen_of(window.area), window.known.ratio.get());
        let place = screen.pixels(window.area);
        let Some(window) = self.windows.get_mut(&piece) else {
            return;
        };
        let part = if window.canvas.is_none() {
            window.canvas = Canvas::new(place.w, place.h).ok();
            area(0, 0, place.w, place.h)
        } else {
            // Whole pixels, and one more on each side
            let low = |value: i32| (value as f64 * ratio).floor() as i32 - 1;
            let high = |value: i32| (value as f64 * ratio).ceil() as i32 + 1;
            let (x, y) = (low(part.x), low(part.y));
            area(x, y, high(part.x + part.w) - x, high(part.y + part.h) - y)
                .common(area(0, 0, place.w, place.h))
        };
        let Some(canvas) = &mut window.canvas else {
            return;
        };
        if part.empty() {
            return;
        }
        canvas.paint(part, ratio, draw);
        let (corner, size, from) = (
            POINT {
                x: place.x,
                y: place.y,
            },
            SIZE_OF {
                cx: place.w,
                cy: place.h,
            },
            POINT::default(),
        );
        let changed = RECT {
            left: part.x,
            top: part.y,
            right: part.x + part.w,
            bottom: part.y + part.h,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let about = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: HDC::default(),
            pptDst: &corner,
            psize: &size,
            hdcSrc: canvas.dc(),
            pptSrc: &from,
            crKey: COLORREF(0),
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: if window.seen {
                &changed
            } else {
                std::ptr::null()
            },
        };
        // SAFETY: everything that `about` points to lives until the call is over. The window is ours.
        unsafe {
            _ = UpdateLayeredWindowIndirect(window.handle, &about);
            if !window.seen {
                window.seen = true;
                _ = ShowWindow(window.handle, SW_SHOWNOACTIVATE);
                let before = if piece.ordinary() {
                    HWND_TOP
                } else {
                    HWND_TOPMOST
                };
                _ = SetWindowPos(
                    window.handle,
                    Some(before),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    fn shape(&mut self, piece: Piece, shape: Shape) {
        if let Some(window) = self.windows.get(&piece)
            && window.known.shape.replace(shape) != shape
            && window.known.inside.get()
        {
            window.known.cursor();
        }
    }

    fn focus(&mut self, piece: Piece) {
        if let Some(window) = self.windows.get(&piece) {
            // SAFETY: the window is ours.
            unsafe {
                _ = ShowWindow(window.handle, SW_SHOW);
                _ = SetForegroundWindow(window.handle);
                _ = SetFocus(Some(window.handle));
            }
        }
    }

    fn front(&self) -> Front {
        // SAFETY: plain questions about a window, which may close at any time. Then they give nothing.
        unsafe {
            let mut window = GetForegroundWindow();
            if window.is_invalid() {
                return Front::default();
            }
            let root = GetAncestor(window, GA_ROOT);
            if !root.is_invalid() {
                window = root;
            }
            let mut process = 0;
            GetWindowThreadProcessId(window, Some(&mut process));
            let own = process == GetCurrentProcessId();
            Front {
                window: window.0 as isize,
                own,
                film: !own && self.fills(window),
            }
        }
    }

    fn focus_window(&mut self, window: isize) {
        let window = HWND(window as *mut c_void);
        // SAFETY: Windows checks the window itself.
        unsafe {
            if IsWindow(Some(window)).as_bool() {
                _ = SetForegroundWindow(window);
            }
        }
    }

    fn below(&self, r: Area) -> Option<Picture> {
        let r = self.screen_of(r).pixels(r);
        shot(r).map(|whole| small(&whole, 14, 4))
    }

    fn caret(&mut self, piece: Piece, place: Point, high: f64) {
        let Some(window) = self.windows.get(&piece) else {
            return;
        };
        let ratio = window.known.ratio.get();
        let (x, y, h) = (
            (place.x * ratio) as i32,
            (place.y * ratio) as i32,
            (high * ratio) as i32,
        );
        // SAFETY: the window is ours, and its context is given back.
        unsafe {
            let context = ImmGetContext(window.handle);
            if context.is_invalid() {
                return;
            }
            let form = COMPOSITIONFORM {
                dwStyle: CFS_POINT,
                ptCurrentPos: POINT { x, y },
                rcArea: RECT::default(),
            };
            _ = ImmSetCompositionWindow(context, &form);
            let form = CANDIDATEFORM {
                dwIndex: 0,
                dwStyle: CFS_EXCLUDE,
                ptCurrentPos: POINT { x, y: y + h },
                rcArea: RECT {
                    left: x,
                    top: y,
                    right: x + 1,
                    bottom: y + h,
                },
            };
            _ = ImmSetCandidateWindow(context, &form);
            _ = ImmReleaseContext(window.handle, context);
        }
    }

    fn blink(&self) -> f64 {
        // SAFETY: a plain question.
        match unsafe { GetCaretBlinkTime() } {
            0 | u32::MAX => 0.0,
            time => time as f64 / 1000.0,
        }
    }

    fn copy(&mut self, text: &str) {
        _ = put_on_clipboard(text);
    }

    fn paste(&self) -> String {
        from_clipboard().unwrap_or_default()
    }
}

use windows::{Win32::Foundation::SIZE as SIZE_OF, core::Error};

impl Desktop {
    /// Whether a window covers the whole screen on which the blossom is, as a film does.
    unsafe fn fills(&self, window: HWND) -> bool {
        // SAFETY: plain questions about a window, which may close at any time. Then they give nothing.
        unsafe {
            let mut name = [0u16; 64];
            let many = GetClassNameW(window, &mut name) as usize;
            let name = String::from_utf16_lossy(&name[..many]);
            if matches!(
                name.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow"
            ) {
                return false;
            }
            // Only maximized: where the taskbar hides itself, that covers the whole screen as well. A film takes the frame away
            if IsZoomed(window).as_bool() && GetWindowLongW(window, GWL_STYLE) & 0xC4_0000 != 0 {
                return false;
            }
            let mut r = RECT::default();
            let extended = DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut r).cast(),
                size_of::<RECT>() as u32,
            );
            if extended.is_err() {
                _ = GetWindowRect(window, &mut r);
            }
            let screen = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            let mut about = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(screen, &mut about).as_bool() || about.rcMonitor != r {
                return false;
            }
            match self.windows.get(&Piece::Pill) {
                Some(pill) if !pill.area.empty() => {
                    let r = self.screen_of(pill.area).pixels(pill.area);
                    let r = RECT {
                        left: r.x,
                        top: r.y,
                        right: r.x + r.w,
                        bottom: r.y + r.h,
                    };
                    MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST) == screen
                }
                _ => true,
            }
        }
    }
}

/// The usual pointers of Windows again. Also for whoever watches this process, when it has ended.
pub fn undress() {
    // SAFETY: a plain call.
    unsafe {
        _ = SystemParametersInfoW(
            SPI_SETCURSORS,
            0,
            None,
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
}

/// The blossom as a sign for the tray and for windows, so many pixels wide.
pub fn icon(set: &str, side: i32) -> Option<HICON> {
    // Painted four times as large, and then made smaller: so its fine parts stay
    let large = side * 4;
    let mut canvas = Canvas::new(large, large).ok()?;
    let all = canvas.whole();
    canvas.paint(all, large as f64 / 84.0, |p| {
        let how = Bloom {
            still: true,
            ..Bloom::new(Mood::Working, set)
        };
        look::blossom(p, at(42.0, 42.0), 74.0, 1.0, how);
    });
    let from = canvas.dots();
    let mut dots = Vec::with_capacity((side * side) as usize);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0u32; 4];
            for b in 0..4 {
                for a in 0..4 {
                    let dot = from[((y * 4 + b) * large + x * 4 + a) as usize];
                    for (n, one) in sum.iter_mut().enumerate() {
                        *one += dot >> (24 - 8 * n) & 255;
                    }
                }
            }
            let [a, r, g, b] = sum;
            let part = |one: u32| (one * 255 / a.max(1)).min(255);
            dots.push((a / 16) << 24 | part(r) << 16 | part(g) << 8 | part(b));
        }
    }
    picture(&dots, side, None).ok()
}

/// An icon, or a pointer with its tip at this place. The colours are as they are, without their alpha in them.
fn picture(dots: &[u32], side: i32, tip: Option<u32>) -> Result<HICON> {
    // SAFETY: the bitmaps are made from memory of the right size and released again.
    unsafe {
        let colour = CreateBitmap(side, side, 1, 32, Some(dots.as_ptr().cast()));
        let mask = CreateBitmap(side, side, 1, 1, None);
        let handle = CreateIconIndirect(&ICONINFO {
            fIcon: tip.is_none().into(),
            xHotspot: tip.unwrap_or(0),
            yHotspot: tip.unwrap_or(0),
            hbmMask: mask,
            hbmColor: colour,
        });
        _ = DeleteObject(colour.into());
        _ = DeleteObject(mask.into());
        handle
    }
}

/// The pointer of Windows gets the look of the agent's. Nothing is written down for good: a restart, `undress`, or signing in again always
/// brings the usual ones back.
fn dressed(ratio: f64) -> Result<bool> {
    let side = ((SIZE + 16.0) * ratio).round_ties_even() as i32;
    let tip = (6.0 * ratio).round_ties_even() as u32;
    let mut canvas = Canvas::new(side, side)?;
    let all = canvas.whole();
    canvas.paint(all, ratio, |p| look::pointer(p, at(6.0, 6.0), SIZE, 0.0));
    // Windows wants the colours as they are, without their alpha in them
    let dots: Vec<u32> = canvas
        .dots()
        .iter()
        .map(|dot| {
            let a = dot >> 24;
            let part = |shift: u32| (dot >> shift & 255) * 255 / a.max(1);
            a << 24 | part(16).min(255) << 16 | part(8).min(255) << 8 | part(0).min(255)
        })
        .collect();
    let handle = picture(&dots, side, Some(tip))?;
    // SAFETY: the copies belong to Windows from then on.
    unsafe {
        let mut worn = false;
        for shape in POINTERS {
            if let Ok(copy) = CopyIcon(handle) {
                worn |= SetSystemCursor(HCURSOR(copy.0), SYSTEM_CURSOR_ID(shape)).is_ok();
            }
        }
        _ = DestroyIcon(handle);
        Ok(worn)
    }
}

/// A picture of a part of the screen, in pixels.
fn shot(r: Area) -> Option<Picture> {
    if r.empty() {
        return None;
    }
    let canvas = Canvas::new(r.w, r.h).ok()?;
    // SAFETY: the context of the screen is given back, and the canvas is as large as what is copied.
    unsafe {
        let screen = GetDC(None);
        let done = BitBlt(
            canvas.dc(),
            0,
            0,
            r.w,
            r.h,
            Some(screen),
            r.x,
            r.y,
            ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0),
        );
        ReleaseDC(None, screen);
        _ = GdiFlush();
        done.ok()?;
    }
    let mut picture = canvas.picture();
    for dot in &mut picture.dots {
        *dot |= 0xff00_0000;
    }
    Some(picture)
}

/// A smaller one: each dot is the average of all that it stands for.
fn small(picture: &Picture, wide: u32, high: u32) -> Picture {
    let share = |n: u32, of: u32, all: u32| {
        (
            n as f64 * all as f64 / of as f64,
            (n + 1) as f64 * all as f64 / of as f64,
        )
    };
    let mut dots = Vec::with_capacity((wide * high) as usize);
    for y in 0..high {
        let (top, bottom) = share(y, high, picture.high);
        for x in 0..wide {
            let (left, right) = share(x, wide, picture.wide);
            let (mut sum, mut all) = ([0f64; 3], 0f64);
            for row in top as u32..(bottom.ceil() as u32).min(picture.high) {
                let part = (row as f64 + 1.0).min(bottom) - (row as f64).max(top);
                for column in left as u32..(right.ceil() as u32).min(picture.wide) {
                    let part =
                        part * ((column as f64 + 1.0).min(right) - (column as f64).max(left));
                    let dot = picture.dots[(row * picture.wide + column) as usize];
                    for (n, one) in sum.iter_mut().enumerate() {
                        *one += (dot >> (16 - 8 * n) & 255) as f64 * part;
                    }
                    all += part;
                }
            }
            let [r, g, b] = sum.map(|one| (one / all.max(1e-9) + 0.5) as u32);
            dots.push(0xff00_0000 | r << 16 | g << 8 | b);
        }
    }
    Picture { wide, high, dots }
}

fn put_on_clipboard(text: &str) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the memory is as large as the text and belongs to Windows once it is handed over.
    unsafe {
        OpenClipboard(None)?;
        let done = (|| {
            EmptyClipboard()?;
            let memory = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2)?;
            let place = GlobalLock(memory).cast::<u16>();
            if place.is_null() {
                return Err(Error::from_win32());
            }
            place.copy_from_nonoverlapping(units.as_ptr(), units.len());
            _ = GlobalUnlock(memory);
            SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(memory.0)))?;
            Ok(())
        })();
        _ = CloseClipboard();
        done
    }
}

fn from_clipboard() -> Result<String> {
    // SAFETY: the text is copied while the clipboard is open, and never read beyond its size.
    unsafe {
        OpenClipboard(None)?;
        let text = GetClipboardData(CF_UNICODETEXT.0 as u32).map(|handle| {
            let memory = HGLOBAL(handle.0);
            let place = GlobalLock(memory).cast::<u16>();
            if place.is_null() {
                return String::new();
            }
            let all = std::slice::from_raw_parts(place, GlobalSize(memory) / 2);
            let end = all.iter().position(|one| *one == 0).unwrap_or(all.len());
            let text = String::from_utf16_lossy(&all[..end]);
            _ = GlobalUnlock(memory);
            text
        });
        _ = CloseClipboard();
        text
    }
}

/// The clock of the pieces, and a way to wait that ends with the next message or at a certain time, to the millisecond.
pub struct Clock {
    began: Instant,
    timer: HANDLE,
}

impl Clock {
    pub fn new() -> Result<Clock> {
        // SAFETY: a plain call. The timer is closed in `drop`.
        let timer = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )?
        };
        Ok(Clock {
            began: Instant::now(),
            timer,
        })
    }

    /// Seconds. They only grow, and say nothing about the time of day.
    pub fn now(&self) -> f64 {
        1000.0 + self.began.elapsed().as_secs_f64()
    }

    /// Wait until then, or until there is a message for this thread.
    pub fn wait(&self, until: f64) {
        let left = (until - self.now()).clamp(0.0, 3600.0);
        if left <= 0.0 {
            return;
        }
        // In steps of 100 nanoseconds, counted from now
        let due = -((left * 1e7) as i64).max(1);
        // SAFETY: `due` lives until the call is over, and the timer is ours.
        unsafe {
            _ = SetWaitableTimer(self.timer, &due, 0, None, None, false);
            MsgWaitForMultipleObjectsEx(
                Some(&[self.timer]),
                INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
        }
    }
}

impl Drop for Clock {
    fn drop(&mut self) {
        // SAFETY: the timer is ours and nobody waits for it any more.
        unsafe { _ = CloseHandle(self.timer) };
    }
}

/// Deal with all messages that wait for this thread. `own`: the ones that belong to no window, such as a shortcut. False: it shall end.
pub fn messages(mut own: impl FnMut(&MSG)) -> bool {
    let mut message = MSG::default();
    // SAFETY: `message` is written by Windows and read afterwards.
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            if message.message == WM_QUIT {
                return false;
            }
            if message.hwnd.is_invalid() {
                own(&message);
            }
            _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_has_the_average_colours() {
        let dots = (0..100)
            .map(|n| if n % 10 < 5 { 0xff00_0000 } else { 0xffff_ffff })
            .collect();
        let picture = Picture {
            wide: 10,
            high: 10,
            dots,
        };
        assert_eq!(small(&picture, 2, 1).dots, [0xff00_0000, 0xffff_ffff]);
        assert_eq!(small(&picture, 1, 1).dots, [0xff80_8080]);
    }

    #[test]
    fn the_clock_waits_as_long_as_it_should() {
        if std::env::var_os("XENODE_NO_CLOCK").is_some() {
            return; // it looks at the clock, and runs alone later
        }
        let clock = Clock::new().expect("a clock");
        let began = clock.now();
        for _ in 0..5 {
            clock.wait(clock.now() + 0.016);
        }
        let gone = clock.now() - began;
        assert!((0.078..0.16).contains(&gone), "{gone}");
    }
}
