//! The program itself, as Windows would start it: on a desktop that nobody sees, with a folder of its own, and without anything that is the same
//! for the whole PC. The user's screen, mouse, keyboard and settings are left alone.
#![cfg(windows)]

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
use xenode_desk::PRODUCT;

struct Unseen {
    desktop: HDESK,
    name: String,
    folder: PathBuf,
}

/// A program on it. It is ended when the test is over, with everything that it has started: that is what the job is for.
struct Program(PROCESS_INFORMATION, HANDLE);

impl Unseen {
    fn new(what: &str) -> Unseen {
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

    fn start(&self, args: &str) -> Program {
        // Another one can be tried as well: the release build, or the installed one
        let own = env!("CARGO_BIN_EXE_xenode-desktop").to_owned();
        let program = std::env::var("XENODE_PROGRAM").unwrap_or(own);
        let line = format!("\"{program}\" {args}");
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
    fn windows(&self) -> Vec<(HWND, String)> {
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
    fn wait(&self, title: &str) -> HWND {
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
    fn ends(&self, seconds: u32) -> Option<u32> {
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

fn close(window: HWND) {
    // SAFETY: a plain message to a window, which may be gone already.
    unsafe { _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

#[test]
fn the_first_start_shows_the_welcome_and_ends_when_it_is_closed() {
    if std::env::var_os("XENODE_NO_CLOCK").is_some() {
        return; // it looks at the clock, and runs alone later
    }
    let place = Unseen::new("welcome");
    let began = Instant::now();
    let app = place.start("--watched");
    let welcome = place.wait("Welcome to");
    println!("the welcome is there after {:?}", began.elapsed());
    // Windows keeps it out of every picture of the screen
    let mut now = 0;
    // SAFETY: a plain question.
    unsafe { GetWindowDisplayAffinity(welcome, &mut now).expect("asked") };
    assert_eq!(now, WDA_EXCLUDEFROMCAPTURE.0);
    // A window like any other: it is in the taskbar, and others may lie over it
    // SAFETY: a plain question.
    let style = WINDOW_EX_STYLE(unsafe { GetWindowLongW(welcome, GWL_EXSTYLE) } as u32);
    assert!(style.contains(WS_EX_APPWINDOW), "{style:?}");
    let others = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    assert_eq!(style & others, WINDOW_EX_STYLE(0), "{style:?}");
    close(welcome);
    assert_eq!(app.ends(10), Some(0));
    let log = std::fs::read_dir(place.folder.join("logs/activity"))
        .expect("a log")
        .count();
    assert_eq!(log, 1);
    assert!(!place.folder.join("logs/problems.log").exists());
}

#[test]
fn afterwards_there_is_only_the_blossom() {
    if std::env::var_os("XENODE_NO_CLOCK").is_some() {
        return; // it looks at the clock, and runs alone later
    }
    let place = Unseen::new("blossom");
    let own = "{\"onboarded\": true, \"cloud_provider\": \"openai\"}";
    std::fs::write(place.folder.join("desk-settings.json"), own).expect("written");
    let app = place.start("--watched");
    let blossom = place.wait(PRODUCT);
    std::thread::sleep(Duration::from_millis(400));
    assert!(!place.windows().iter().any(|one| one.1.contains("Welcome")));
    // It is not in the taskbar and never takes the keyboard
    // SAFETY: a plain question.
    let style = unsafe { GetWindowLongW(blossom, GWL_EXSTYLE) } as u32;
    assert!(style & WS_EX_TOOLWINDOW.0 != 0 && style & WS_EX_TOPMOST.0 != 0);
    // Started once more, the first one shows its field, and the second one ends at once
    let second = place.start("--watched");
    assert_eq!(second.ends(10), Some(0));
    assert_eq!(app.ends(1), None, "it goes on");
}

#[test]
fn it_is_started_again_after_a_crash() {
    if std::env::var_os("XENODE_NO_CLOCK").is_some() {
        return; // it looks at the clock, and runs alone later
    }
    let place = Unseen::new("crash");
    std::fs::write(
        place.folder.join("desk-settings.json"),
        "{\"onboarded\": true}",
    )
    .expect("written");
    let watcher = place.start("");
    let first = place.wait(PRODUCT);
    let of = |window: HWND| {
        let mut process = 0;
        // SAFETY: a plain question about a window.
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        process
    };
    let app = of(first);
    std::thread::sleep(Duration::from_millis(500)); // it has given a sign of life by now
    // SAFETY: this is the process that this test has started.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, false, app).expect("our own process");
        TerminateProcess(handle, 5).expect("ended");
        _ = CloseHandle(handle);
    }
    let began = Instant::now();
    let again = loop {
        assert!(
            began.elapsed() < Duration::from_secs(15),
            "it did not come back"
        );
        std::thread::sleep(Duration::from_millis(50));
        let new = place
            .windows()
            .into_iter()
            .map(|one| of(one.0))
            .find(|one| *one != app);
        if let Some(new) = new {
            break new;
        }
    };
    assert_ne!(again, app);
    assert_eq!(watcher.ends(0), None);
    // The new one is ended together with its watcher
    drop(watcher);
    // SAFETY: this is the process that the watcher of this test has started.
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, again) {
            _ = TerminateProcess(handle, 0);
            _ = CloseHandle(handle);
        }
    }
}
