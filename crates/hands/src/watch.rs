//! Whoever takes the mouse or the keyboard while a task runs stops it at once. What this program sends itself has a mark and is not taken for
//! the hand of the user. The watch only listens: it changes nothing and holds nothing back.

use crate::input::{self, OURS};
use std::{
    cell::RefCell,
    sync::{Arc, mpsc},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::*,
};

/// Seconds between two presses of Escape that belong together.
const TWICE: f64 = 1.0;
/// It was sent by a program.
const INJECTED: u32 = 0x10;

/// Codes that Windows gives no key. Some programs press one now and then to look busy, or to get the keyboard.
fn is_empty(code: u32) -> bool {
    matches!(
        code,
        0x07 | 0x0A | 0x0B | 0x0E | 0x0F | 0x3A..=0x40 | 0x5E | 0x88..=0x8F | 0x97..=0x9F | 0xB8 | 0xB9 | 0xE0
            | 0xE8 | 0xFC
    )
}

/// What came from the mouse or the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Key { code: u32, flags: u32 },
    Button,
    Wheel,
}

/// What the watch asks about where something was done.
pub trait Place: Send {
    /// A click there does not end the task: our own question, or a board on which the user plays.
    fn mouse_allowed(&self) -> bool;
    /// The keyboard belongs to our own question.
    fn keys_allowed(&self) -> bool;
}

/// Tells what it means for the task.
pub struct Judge {
    place: Box<dyn Place>,
    escape: Option<f64>,
}

impl Judge {
    pub fn new(place: Box<dyn Place>) -> Judge {
        Judge {
            place,
            escape: None,
        }
    }

    /// Why the task has to stop now. None: it goes on. `ours`: this program has sent it.
    pub fn heard(&mut self, act: Act, ours: bool, now: f64) -> Option<&'static str> {
        if ours {
            return None;
        }
        if let Act::Key { code, flags } = act {
            // Such a key from a program is not the user taking over. Every real key still is, and so is every key with a meaning
            if flags & INJECTED != 0 && is_empty(code) {
                return None;
            }
            if code == input::ESCAPE as u32 {
                if self
                    .escape
                    .is_some_and(|before| (0.0..=TWICE).contains(&(now - before)))
                {
                    self.escape = None;
                    return Some("Esc twice: stopping");
                }
                self.escape = Some(now);
            }
        }
        match act {
            Act::Key { .. } if self.place.keys_allowed() => None,
            Act::Button if self.place.mouse_allowed() => None,
            Act::Key { .. } => Some("you took over (key down): stopping"),
            Act::Button => Some("you took over (mouse down): stopping"),
            Act::Wheel => Some("you took over (scroll): stopping"),
        }
    }
}

struct Hook {
    judge: Judge,
    stop: Arc<dyn Fn(&'static str) + Send + Sync>,
    began: Instant,
}

impl Hook {
    fn heard(&mut self, act: Act, ours: bool) {
        let now = self.began.elapsed().as_secs_f64();
        if let Some(why) = self.judge.heard(act, ours, now) {
            (self.stop)(why);
        }
    }
}

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

fn told(act: Act, ours: bool) {
    HOOK.with(|hook| {
        // While one is judged, Windows may bring the next one
        if let Ok(mut hook) = hook.try_borrow_mut()
            && let Some(hook) = &mut *hook
        {
            hook.heard(act, ours);
        }
    });
}

unsafe extern "system" fn keyboard(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    if code >= 0 && [WM_KEYDOWN, WM_SYSKEYDOWN].contains(&(what.0 as u32)) {
        // SAFETY: Windows gives this structure with a code that is not negative.
        let one = unsafe { &*(about.0 as *const KBDLLHOOKSTRUCT) };
        let act = Act::Key {
            code: one.vkCode,
            flags: one.flags.0,
        };
        told(act, one.dwExtraInfo == OURS);
    }
    // SAFETY: the next one gets the same.
    unsafe { CallNextHookEx(None, code, what, about) }
}

unsafe extern "system" fn mouse(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    let act = match what.0 as u32 {
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => Some(Act::Button),
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => Some(Act::Wheel),
        _ => None, // the pointer may be moved
    };
    if let Some(act) = act.filter(|_| code >= 0) {
        // SAFETY: Windows gives this structure with a code that is not negative.
        let one = unsafe { &*(about.0 as *const MSLLHOOKSTRUCT) };
        told(act, one.dwExtraInfo == OURS);
    }
    // SAFETY: the next one gets the same.
    unsafe { CallNextHookEx(None, code, what, about) }
}

/// Listens until it is dropped.
pub struct Watch {
    thread: Option<JoinHandle<()>>,
    id: u32,
}

impl Watch {
    /// `stop` is called with the reason, in a thread of its own, while Windows waits: it has to be quick.
    pub fn start(
        place: Box<dyn Place>,
        stop: Arc<dyn Fn(&'static str) + Send + Sync>,
    ) -> Result<Watch, String> {
        let (tell, ready) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("watch".into())
            .spawn(move || listen(place, stop, &tell))
            .map_err(|why| why.to_string())?;
        let id = ready
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "input monitor startup timed out".to_owned())??;
        Ok(Watch {
            thread: Some(thread),
            id,
        })
    }
}

fn listen(
    place: Box<dyn Place>,
    stop: Arc<dyn Fn(&'static str) + Send + Sync>,
    tell: &mpsc::Sender<Result<u32, String>>,
) {
    let mut message = MSG::default();
    // SAFETY: the hooks are taken away in the thread that has set them, and it answers messages as long as they are there.
    unsafe {
        // This thread gets its queue before somebody can tell it to end
        _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        HOOK.with(|hook| {
            *hook.borrow_mut() = Some(Hook {
                judge: Judge::new(place),
                stop,
                began: Instant::now(),
            });
        });
        let program = GetModuleHandleW(None).ok().map(Into::into);
        let keys = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), program, 0) {
            Ok(one) => one,
            Err(why) => {
                _ = tell.send(Err(format!("could not install keyboard hook ({why})")));
                return;
            }
        };
        let buttons = match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), program, 0) {
            Ok(one) => one,
            Err(why) => {
                _ = UnhookWindowsHookEx(keys);
                _ = tell.send(Err(format!("could not install mouse hook ({why})")));
                return;
            }
        };
        _ = tell.send(Ok(GetCurrentThreadId()));
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {}
        _ = UnhookWindowsHookEx(keys);
        _ = UnhookWindowsHookEx(buttons);
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: a message to our own thread.
        unsafe { _ = PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct At(bool, bool);

    impl Place for At {
        fn mouse_allowed(&self) -> bool {
            self.0
        }
        fn keys_allowed(&self) -> bool {
            self.1
        }
    }

    fn key(code: u32) -> Act {
        Act::Key { code, flags: 0 }
    }

    #[test]
    fn any_real_key_or_click_stops() {
        let mut judge = Judge::new(Box::new(At(false, false)));
        assert_eq!(judge.heard(key(0x41), true, 0.0), None);
        assert!(judge.heard(key(0x41), false, 0.0).is_some());
        assert!(judge.heard(Act::Button, false, 0.0).is_some());
        assert!(judge.heard(Act::Wheel, false, 0.0).is_some());
        assert_eq!(judge.heard(Act::Button, true, 0.0), None);
    }

    #[test]
    fn an_answer_to_our_own_question_does_not_stop() {
        let mut judge = Judge::new(Box::new(At(true, true)));
        assert_eq!(judge.heard(key(0x0D), false, 0.0), None);
        assert_eq!(judge.heard(Act::Button, false, 0.0), None);
        assert!(judge.heard(Act::Wheel, false, 0.0).is_some());
        // Escape twice stops even there
        assert_eq!(judge.heard(key(0x1B), false, 5.0), None);
        assert_eq!(
            judge.heard(key(0x1B), false, 5.9),
            Some("Esc twice: stopping")
        );
        assert_eq!(judge.heard(key(0x1B), false, 6.0), None);
        assert_eq!(judge.heard(key(0x1B), false, 7.1), None);
    }

    #[test]
    fn a_program_that_looks_busy_does_not_stop() {
        let mut judge = Judge::new(Box::new(At(false, false)));
        let sent = |code| Act::Key {
            code,
            flags: INJECTED,
        };
        for code in [0x07, 0x3A, 0x40, 0x8F, 0xE8, 0xFC] {
            assert_eq!(judge.heard(sent(code), false, 0.0), None, "{code:#x}");
            assert!(judge.heard(key(code), false, 0.0).is_some(), "{code:#x}");
        }
        assert!(judge.heard(sent(0x41), false, 0.0).is_some());
        assert!(judge.heard(sent(0x7E), false, 0.0).is_some()); // F15 is a real one
    }
}
