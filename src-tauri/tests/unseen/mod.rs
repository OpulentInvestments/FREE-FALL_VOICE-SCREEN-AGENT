//! A desktop that nobody sees, and programs on it. The user's screen, mouse, keyboard and settings are left alone.
#![allow(dead_code)]

use std::{
    ffi::c_void,
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{JobObjects::*, StationsAndDesktops::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, HSTRING, PWSTR},
};

pub struct Unseen {
    pub desktop: HDESK,
    name: String,
    /// The things of the user, invented.
    pub folder: PathBuf,
}

// SAFETY: the handle of a desktop is a number, which every thread of this process may use.
unsafe impl Sync for Unseen {}

/// A program on it. It is ended when the test is over, with everything that it has started: that is what the job is for.
pub struct Program(pub PROCESS_INFORMATION, HANDLE);

impl Unseen {
    pub fn new(what: &str) -> Unseen {
        let name = format!("xenode-{what}-{}", std::process::id());
        // SAFETY: the desktop is closed in `drop`.
        let desktop = unsafe {
            CreateDesktopW(
                &HSTRING::from(&name),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                GENERIC_ALL.0,
                None,
            )
        };
        let folder = std::env::temp_dir().join(&name);
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        Unseen {
            desktop: desktop.expect("a desktop of its own"),
            name,
            folder,
        }
    }

    pub fn start(&self, args: &str) -> Program {
        // Another one can be tried as well: the release build, or the installed one
        let own = env!("CARGO_BIN_EXE_xenode-desktop").to_owned();
        let program = std::env::var("XENODE_PROGRAM").unwrap_or(own);
        self.run(&format!("\"{program}\" {args}"))
    }

    /// A program with what it is told, as one line.
    pub fn run(&self, line: &str) -> Program {
        let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
        let mut desktop: Vec<u16> = self.name.encode_utf16().chain([0]).collect();
        // The surroundings of this process, with the folder and without what would touch the whole PC
        let mut all: Vec<u16> = Vec::new();
        let own = [
            ("XENODE_HOME".to_owned(), self.folder.display().to_string()),
            ("XENODE_HARMLESS".to_owned(), "1".to_owned()),
        ];
        let vars = std::env::vars()
            .filter(|one| !one.0.starts_with("XENODE") && !one.0.starts_with("FREEFALL"));
        for (name, value) in vars.chain(own) {
            all.extend(format!("{name}={value}").encode_utf16().chain([0]));
        }
        all.push(0);
        let about = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desktop.as_mut_ptr()),
            ..Default::default()
        };
        let mut made = PROCESS_INFORMATION::default();
        // SAFETY: all of it lives until the call is over. The handles are closed in `drop`.
        unsafe {
            CreateProcessW(
                None,
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW | CREATE_SUSPENDED,
                Some(all.as_ptr().cast::<c_void>()),
                None,
                &about,
                &mut made,
            )
            .expect("it starts");
        }
        let mut ends = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        ends.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: `ends` has the size that is told. The program begins only when it belongs to the job, which is closed in `drop`.
        let job = unsafe {
            let job = CreateJobObjectW(None, None).expect("a job");
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const ends).cast(),
                size_of_val(&ends) as u32,
            )
            .expect("its rules");
            AssignProcessToJobObject(job, made.hProcess).expect("it belongs to the job");
            ResumeThread(made.hThread);
            job
        };
        Program(made, job)
    }

    /// The titles of all windows that can be seen there, with their handles.
    pub fn windows(&self) -> Vec<(HWND, String)> {
        unsafe extern "system" fn one(window: HWND, found: LPARAM) -> BOOL {
            // SAFETY: `found` is the list below, which waits until this is over.
            unsafe {
                if IsWindowVisible(window).as_bool() {
                    let mut title = [0u16; 128];
                    let many = GetWindowTextW(window, &mut title) as usize;
                    let list = &mut *(found.0 as *mut Vec<(HWND, String)>);
                    list.push((window, String::from_utf16_lossy(&title[..many])));
                }
            }
            true.into()
        }
        let mut found = Vec::new();
        // SAFETY: Windows calls `one` with the address of `found` while this call lasts.
        unsafe {
            _ = EnumDesktopWindows(
                Some(self.desktop),
                Some(one),
                LPARAM(&raw mut found as isize),
            )
        };
        found
    }

    /// Wait until there is such a window.
    pub fn wait(&self, title: &str) -> HWND {
        let began = Instant::now();
        while began.elapsed() < Duration::from_secs(15) {
            if let Some((window, _)) = self.windows().into_iter().find(|one| one.1.contains(title))
            {
                return window;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("no window “{title}”, only {:?}", self.windows());
    }
}

impl Drop for Unseen {
    fn drop(&mut self) {
        // SAFETY: nobody uses it any more.
        unsafe { _ = CloseDesktop(self.desktop) };
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Program {
    /// Its exit code, when it ends in time.
    pub fn ends(&self, seconds: u32) -> Option<u32> {
        let mut code = 0;
        // SAFETY: plain questions about our own handle.
        unsafe {
            if WaitForSingleObject(self.0.hProcess, seconds * 1000) != WAIT_OBJECT_0 {
                return None;
            }
            GetExitCodeProcess(self.0.hProcess, &mut code).ok()?;
        }
        Some(code)
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        // SAFETY: these are our own handles. A program that has ended already is not touched by this.
        unsafe {
            _ = TerminateProcess(self.0.hProcess, 1);
            _ = CloseHandle(self.1);
            _ = CloseHandle(self.0.hProcess);
            _ = CloseHandle(self.0.hThread);
        }
    }
}
