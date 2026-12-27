//! The desk on the real screen: one thread with its messages, its windows and its clock.

use crate::{Desk, moving, store::Settings, system::System, tray, watch::tell};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0},
        System::Threading::{CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject},
        UI::WindowsAndMessaging::WM_HOTKEY,
    },
    core::{HSTRING, Result},
};
use xenode_float::win::{Clock, Desktop, Event, messages};
use xenode_moving::Real;

/// Seconds after which it looks whether somebody has started the app once more.
const DOOR: f64 = 0.5;
/// Seconds between two signs of life for whoever watches it.
const LIFE: f64 = 2.0;

/// The only one of its kind for this user. Somebody who starts the app once more knocks at the door of this one, and the installer asks it to
/// leave.
struct Alone {
    mutex: HANDLE,
    knock: HANDLE,
    leave: HANDLE,
}

/// The name under which it is known to its own kind.
pub(crate) fn mark() -> String {
    let mut name = xenode_home::name();
    if std::env::var_os("XENODE_HOME").is_some() {
        // One with a folder of its own, for tests, does not meet the usual one
        let mut hasher = DefaultHasher::new();
        xenode_home::folder().hash(&mut hasher);
        name += &format!("-{:x}", hasher.finish());
    }
    name
}

impl Alone {
    /// None: another one runs already, and shows itself now.
    fn new() -> Result<Option<Alone>> {
        let name = mark();
        // SAFETY: plain calls. The handles are closed in `drop`.
        unsafe {
            let mutex = CreateMutexW(None, false, &HSTRING::from(format!("{name}Singleton")))?;
            let other = GetLastError() == ERROR_ALREADY_EXISTS;
            let knock = CreateEventW(None, false, false, &HSTRING::from(format!("{name}Show")))?;
            let leave = CreateEventW(None, false, false, &HSTRING::from(format!("{name}Quit")))?;
            let alone = Alone {
                mutex,
                knock,
                leave,
            };
            if other {
                _ = SetEvent(alone.knock);
                return Ok(None);
            }
            Ok(Some(alone))
        }
    }

    fn knocked(&self) -> bool {
        // SAFETY: a plain question about our own handle.
        unsafe { WaitForSingleObject(self.knock, 0) == WAIT_OBJECT_0 }
    }

    /// The installer wants its place.
    fn leaves(&self) -> bool {
        // SAFETY: a plain question about our own handle.
        unsafe { WaitForSingleObject(self.leave, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        // SAFETY: nobody uses them any more.
        unsafe {
            _ = CloseHandle(self.leave);
            _ = CloseHandle(self.knock);
            _ = CloseHandle(self.mutex);
        }
    }
}

/// Run it until the user closes it. Gives how it has ended.
pub fn run() -> Result<i32> {
    let was = std::env::var_os(crate::watch::WAS);
    let Some(alone) = Alone::new()? else {
        return Ok(0);
    };
    // The things of the user in the old app come first of all: then the first picture has their colours already
    let (before, mut settings) = (Arc::new(Real::new()), Settings::load());
    let taken = moving::first(&*before, &mut settings);
    let (system, errands) = System::new()?;
    crate::parts::take_typeface();
    let signs = system.tray_events();
    let mut desktop = Desktop::new()?;
    // For tests: nothing that is the same for the whole PC is touched
    let harmless = std::env::var_os("XENODE_HARMLESS").is_some();
    desktop.harmless = harmless;
    let (happened, clock) = (desktop.happened(), Clock::new()?);
    let mut desk = Desk::new(Box::new(desktop), Box::new(system), settings, clock.now());
    desk.begin_log();
    desk.tell_lacks();
    desk.meet_old(before, taken, !harmless);
    tell("alive");
    desk.begin();
    desk.listen_from_now(was.is_some());
    if let Some(was) = was {
        desk.back_again(&was.to_string_lossy());
    }
    let mut life = clock.now();
    loop {
        let mut keys = Vec::new();
        let goes_on = messages(|message| {
            if message.message == WM_HOTKEY {
                keys.push(message.wParam.0);
            }
        });
        if !goes_on {
            desk.quit();
        }
        desk.now = clock.now();
        for key in keys {
            desk.shortcut(key);
        }
        for event in happened.take() {
            match event {
                Event::Input(piece, what) => desk.input(piece, what),
                Event::Screens => desk.float.screens(),
                Event::Settings => desk.look_again(),
                Event::Moved(piece) => desk.moved(piece),
                Event::Close(piece) => desk.close(piece),
            }
        }
        for event in signs.take() {
            match event {
                tray::Event::Click => desk.type_something(),
                tray::Event::Menu => desk.open_menu(),
            }
        }
        while let Ok(errand) = errands.try_recv() {
            errand(&mut desk);
        }
        if alone.knocked() {
            desk.knocked();
        }
        if alone.leaves() && desk.over.is_none() {
            desk.quit();
        }
        if desk.now >= life {
            life = desk.now + LIFE;
            tell("alive");
            tell(&format!("doing {}", desk.doing()));
        }
        let next = desk.tick();
        if let Some(code) = desk.over {
            return Ok(code);
        }
        clock.wait(next.min(life).min(desk.now + DOOR));
    }
}
