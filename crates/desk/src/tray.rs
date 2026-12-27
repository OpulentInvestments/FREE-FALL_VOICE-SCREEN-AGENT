//! The sign beside the clock.

use std::{cell::RefCell, collections::VecDeque, rc::Rc};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIM_SETVERSION, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, Result, w},
};
use xenode_float::win::icon;

const CLASS: PCWSTR = w!("XenodeTray");
const SAID: u32 = WM_APP + 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A click with the left button.
    Click,
    /// The menu is wanted.
    Menu,
}

/// What happened to it, one after the other.
#[derive(Clone, Default)]
pub struct Events(Rc<RefCell<VecDeque<Event>>>);

impl Events {
    pub fn take(&self) -> Vec<Event> {
        self.0.borrow_mut().drain(..).collect()
    }
}

struct Known {
    events: Events,
    /// Windows has started its taskbar anew: the sign has to be put there again.
    anew: u32,
    now: RefCell<NOTIFYICONDATAW>,
}

pub struct Tray {
    window: HWND,
    known: Box<Known>,
    set: String,
    there: bool,
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
) -> LRESULT {
    // SAFETY: the address was put there by `Tray::new` and is taken away before `Known` is dropped. All of it runs on one thread.
    unsafe {
        let known = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Known;
        if let Some(known) = known.as_ref() {
            if message == SAID {
                let event = match long.0 as u32 & 0xffff {
                    NIN_SELECT => Some(Event::Click),
                    WM_CONTEXTMENU => Some(Event::Menu),
                    _ => None,
                };
                known.events.0.borrow_mut().extend(event);
                return LRESULT(0);
            }
            if message == known.anew {
                add(&known.now.borrow());
            }
        }
        DefWindowProcW(window, message, wide, long)
    }
}

/// Whether Windows has taken it.
fn add(data: &NOTIFYICONDATAW) -> bool {
    // SAFETY: Windows reads the structure while the calls last.
    unsafe {
        let there = Shell_NotifyIconW(NIM_ADD, data).as_bool();
        _ = Shell_NotifyIconW(NIM_SETVERSION, data);
        there
    }
}

impl Tray {
    pub fn new() -> Result<Tray> {
        // SAFETY: plain calls. `known` has a fixed address in its box, and is dropped only after the window is destroyed.
        unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: GetModuleHandleW(None)?.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassW(&class); // it may be there already
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(class.hInstance),
                None,
            )?;
            let known = Box::new(Known {
                events: Events::default(),
                anew: RegisterWindowMessageW(w!("TaskbarCreated")),
                now: RefCell::new(NOTIFYICONDATAW {
                    cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: window,
                    uID: 1,
                    uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
                    uCallbackMessage: SAID,
                    Anonymous: windows::Win32::UI::Shell::NOTIFYICONDATAW_0 {
                        uVersion: NOTIFYICON_VERSION_4,
                    },
                    ..Default::default()
                }),
            });
            SetWindowLongPtrW(window, GWLP_USERDATA, &raw const *known as isize);
            Ok(Tray {
                window,
                known,
                set: String::new(),
                there: false,
            })
        }
    }

    pub fn events(&self) -> Events {
        self.known.events.clone()
    }

    /// `tip`: what it says under the mouse. `set`: the colours of the blossom.
    pub fn show(&mut self, tip: &str, set: &str) {
        let mut data = self.known.now.borrow_mut();
        if self.set != set {
            // SAFETY: a plain question.
            let side = unsafe { GetSystemMetrics(SM_CXSMICON) };
            if let Some(new) = icon(set, side) {
                let old = std::mem::replace(&mut data.hIcon, new);
                // SAFETY: Windows keeps its own copy of the old one.
                unsafe { _ = DestroyIcon(old) };
                self.set = set.to_owned();
            }
        }
        let mut letters: Vec<u16> = tip.encode_utf16().take(127).collect();
        letters.resize(128, 0);
        data.szTip.copy_from_slice(&letters);
        if self.there {
            // SAFETY: Windows reads the structure while the call lasts.
            self.there = unsafe { Shell_NotifyIconW(NIM_MODIFY, &*data) }.as_bool();
        }
        if !self.there {
            self.there = add(&data);
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let data = self.known.now.borrow();
        // SAFETY: the window belongs to this thread, and forgets what it knows before that is dropped.
        unsafe {
            if self.there {
                _ = Shell_NotifyIconW(NIM_DELETE, &*data);
            }
            _ = DestroyIcon(data.hIcon);
            SetWindowLongPtrW(self.window, GWLP_USERDATA, 0);
            _ = DestroyWindow(self.window);
        }
    }
}
