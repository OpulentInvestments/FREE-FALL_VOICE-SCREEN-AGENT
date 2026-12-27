//! The installer itself: it is run on this PC, on a desktop that nobody sees, into a folder below `target`. The app is started from there, renewed
//! while it runs, and removed again. Afterwards nothing of it is left. Only when `XENODE_INSTALLER` names an installer:
//!
//!     XENODE_INSTALLER=target/pack/release/bundle/nsis/NAME_0.1.0_x64-setup.exe cargo test -p xenode-desktop --test installed -- --nocapture
//!
//! It does nothing at all when the app is installed on this PC already.
#![cfg(windows)]

mod unseen;

use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use unseen::{Program, Unseen};
use windows::{
    Win32::{
        Foundation::*,
        System::StationsAndDesktops::{HDESK, SetThreadDesktop},
        UI::{Input::KeyboardAndMouse::IsWindowEnabled, WindowsAndMessaging::*},
    },
    core::BOOL,
};
use xenode_desk::PRODUCT;
use xenode_update::{Newest, install};

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

fn entry() -> String {
    format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{PRODUCT}")
}

/// A value of the registry, as the tool of Windows tells it. None: there is none.
fn reg(key: &str, name: &str) -> Option<String> {
    let out = Command::new("reg")
        .args(["query", key, "/v", name])
        .output()
        .expect("reg is there");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with(name))?;
    let value = line
        .split("REG_SZ")
        .nth(1)
        .or_else(|| line.split("REG_DWORD").nth(1))?;
    Some(value.trim().to_owned())
}

fn sign() -> PathBuf {
    let roaming = std::env::var_os("APPDATA").expect("a folder");
    Path::new(&roaming)
        .join(r"Microsoft\Windows\Start Menu\Programs")
        .join(format!("{PRODUCT}.lnk"))
}

/// Wait until something is so.
fn until(what: &str, seconds: u64, mut so: impl FnMut() -> bool) {
    let began = Instant::now();
    while !so() {
        assert!(began.elapsed() < Duration::from_secs(seconds), "{what}");
        thread::sleep(Duration::from_millis(50));
    }
}

struct Place {
    unseen: Unseen,
    setup: PathBuf,
    into: PathBuf,
    /// Started by the test. They are ended when it breaks off.
    all: Vec<Program>,
}

impl Place {
    fn program(&self) -> PathBuf {
        self.into.join(format!("{PRODUCT}.exe"))
    }

    fn install(&self, more: &str) {
        let line = format!(
            "\"{}\" /S {more} /D={}",
            self.setup.display(),
            self.into.display()
        );
        let code = self.unseen.run(&line).ends(120);
        assert_eq!(code, Some(0), "{line}");
    }

    fn remove(&self, more: &str) {
        let line = format!(
            "\"{}\" /S {more}",
            self.into.join("uninstall.exe").display()
        );
        // It goes on in a copy of itself, so that it can take itself away as well. The job has to live until that copy is done
        let run = self.unseen.run(&line);
        assert_eq!(run.ends(60), Some(0));
        until("it is still there", 60, || !self.into.exists());
        until("its entry is still there", 5, || {
            reg(&entry(), "DisplayName").is_none()
        });
        assert!(!sign().exists());
    }

    /// Every process that runs from the installed program.
    fn running(&self) -> Vec<String> {
        let wanted = self.program().display().to_string().to_lowercase();
        let ask = "Get-Process | Where-Object Path | ForEach-Object { \"$($_.Id) $($_.Path)\" }";
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", ask])
            .output()
            .expect("asked");
        let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
        text.lines()
            .filter(|line| line.ends_with(&wanted))
            .map(str::to_owned)
            .collect()
    }
}

/// What stands on a page of the installer, and its button.
fn page(window: HWND) -> (Vec<String>, HWND) {
    unsafe extern "system" fn one(window: HWND, found: LPARAM) -> BOOL {
        let mut text = [0u16; 600];
        // SAFETY: `found` is the list below. The letters are written into `text`, which is as long as is told.
        unsafe {
            let many = SendMessageW(
                window,
                WM_GETTEXT,
                Some(WPARAM(text.len())),
                Some(LPARAM(text.as_mut_ptr() as isize)),
            );
            if IsWindowVisible(window).as_bool() && many.0 > 0 {
                (*(found.0 as *mut Vec<String>))
                    .push(String::from_utf16_lossy(&text[..many.0 as usize]));
            }
        }
        true.into()
    }
    let mut found: Vec<String> = Vec::new();
    // SAFETY: Windows calls `one` with the address of `found` while this call lasts.
    unsafe {
        _ = EnumChildWindows(Some(window), Some(one), LPARAM(&raw mut found as isize));
        (found, GetDlgItem(Some(window), 1).unwrap_or_default())
    }
}

/// Go through the pages as the user would. Gives what stood on each one.
fn walk(
    unseen: &Unseen,
    title: &str,
    pages: usize,
    before: impl Fn(usize, HWND),
) -> Vec<Vec<String>> {
    let window = unseen.wait(title);
    let mut all: Vec<Vec<String>> = Vec::new();
    let began = Instant::now();
    while all.len() < pages {
        assert!(began.elapsed() < Duration::from_secs(120), "{all:?}");
        thread::sleep(Duration::from_millis(300));
        let (texts, button) = page(window);
        // SAFETY: a plain question and a plain message to a window that may be gone already.
        unsafe {
            if texts.is_empty()
                || !IsWindowEnabled(button).as_bool()
                || all.last().is_some_and(|last| *last == texts)
            {
                continue;
            }
            before(all.len(), window);
            all.push(texts);
            _ = PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0));
        }
    }
    all
}

/// Only a helper for the test below, which starts it on the desktop that nobody sees: there it does what the app does after a yes.
#[test]
fn helper() {
    let home = std::env::var_os("XENODE_HOME").map(PathBuf::from);
    let Some(told) = home.and_then(|home| fs::read_to_string(home.join("renew.json")).ok()) else {
        return;
    };
    let (setup, into): (PathBuf, PathBuf) = serde_json::from_str(&told).expect("two folders");
    let data = fs::read(&setup).expect("an installer");
    let newest = Newest {
        product: String::new(),
        version: String::new(),
        file: String::new(),
        size: data.len() as u64,
        sha256: format!("{:x}", Sha256::digest(&data)),
        news: String::new(),
    };
    assert_eq!(install(&setup, &newest, &into, &[]), Ok(()));
}

#[test]
fn it_is_installed_renewed_and_removed_without_a_trace() {
    let Ok(setup) = std::env::var("XENODE_INSTALLER") else {
        return println!("left out: XENODE_INSTALLER names no installer");
    };
    assert!(
        reg(&entry(), "DisplayName").is_none(),
        "the app is installed on this PC, and stays as it is"
    );
    let own = xenode_name();
    assert!(
        reg(RUN, &own).is_none(),
        "Windows starts the app on this PC, and that stays as it is"
    );
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("installed");
    _ = fs::remove_dir_all(&target);
    let mut place = Place {
        unseen: Unseen::new("installed"),
        setup: fs::canonicalize(&setup)
            .expect("an installer")
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .into(),
        into: target.join(PRODUCT),
        all: Vec::new(),
    };
    let home = place.unseen.folder.clone();
    fs::write(home.join("desk-settings.json"), "{\"onboarded\": true}").expect("written");

    // ---- installed, asking nothing
    let began = Instant::now();
    place.install("");
    println!("installed after {:?}", began.elapsed());
    let program = place.program();
    assert!(program.is_file() && place.into.join("uninstall.exe").is_file());
    assert!(place.into.join("licences").join("rust.txt").is_file());
    let of = |name: &str| reg(&entry(), name).unwrap_or_default();
    assert_eq!(of("DisplayName"), PRODUCT);
    assert_eq!(of("DisplayVersion"), env!("CARGO_PKG_VERSION"));
    assert_eq!(of("InstallLocation"), place.into.display().to_string());
    assert_eq!(
        of("QuietUninstallString"),
        format!("\"{}\" /S", place.into.join("uninstall.exe").display())
    );
    assert!(sign().is_file(), "it is in the Start menu");
    let list = fs::read_dir(&place.into).expect("a folder");
    let list: Vec<String> = list
        .map(|one| {
            one.expect("a file")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    println!("there are {list:?}");
    let packed = fs::read_to_string(
        place
            .into
            .join(format!("packed-{}.txt", env!("CARGO_PKG_VERSION"))),
    )
    .expect("a list");
    for line in packed.lines() {
        let mut parts = line.split('\t');
        let (name, size) = (parts.next().expect("a name"), parts.next().expect("a size"));
        let there = fs::metadata(place.into.join(name)).expect(name).len();
        assert_eq!(there.to_string(), size, "{name}");
    }

    // ---- the app starts from there
    let watcher = place.unseen.run(&format!("\"{}\"", program.display()));
    place.unseen.wait(PRODUCT);
    until("no sign of life", 10, || {
        home.join("logs").join("activity").is_dir()
    });
    for file in fs::read_dir(home.join("logs").join("activity")).expect("a log") {
        let text = fs::read_to_string(file.expect("a file").path()).expect("a log");
        for line in text.lines().filter(|line| line.contains("LACKS")) {
            println!("it says: {line}");
        }
    }
    assert_eq!(place.running().len(), 2, "the watcher and the app");
    // Windows starts it, as the settings do it
    let start = format!("\"{}\"", program.display());
    let set = Command::new("reg")
        .args(["add", RUN, "/v", &own, "/t", "REG_SZ", "/d", &start, "/f"])
        .output();
    assert!(set.expect("set").status.success());

    // ---- a new version comes while it runs
    let before = place.running();
    let began = Instant::now();
    let told = serde_json::to_string(&(&place.setup, &place.into)).expect("two folders");
    fs::write(home.join("renew.json"), told).expect("written");
    let this = std::env::current_exe().expect("this test");
    let helper = place
        .unseen
        .run(&format!("\"{}\" --exact helper", this.display()));
    assert_eq!(helper.ends(60), Some(0), "the installer was started");
    assert_eq!(watcher.ends(60), Some(0), "the old one has closed itself");
    until("the new one was not started", 90, || {
        let now = place.running();
        now.len() == 2 && now.iter().all(|one| !before.contains(one))
    });
    println!("renewed after {:?}", began.elapsed());
    assert!(!place.into.join(format!("{PRODUCT}.exe.new")).exists());
    assert_eq!(
        reg(RUN, &own).as_deref(),
        Some(start.as_str()),
        "Windows starts it as before"
    );
    assert!(home.join("desk-settings.json").is_file());
    place.all.push(watcher);

    // ---- removed while it runs
    place.unseen.wait(PRODUCT);
    place.remove("");
    assert!(place.running().is_empty());
    assert_eq!(reg(RUN, &own), None, "Windows does not start it any more");
    assert!(
        home.join("desk-settings.json").is_file(),
        "the things of the user stay"
    );

    // ---- by hand, page after page
    let line = format!("\"{}\" /D={}", place.setup.display(), place.into.display());
    let setup = place.unseen.run(&line);
    let desktop = place.unseen.desktop;
    let title = format!("{PRODUCT} {}", env!("CARGO_PKG_VERSION"));
    // Whoever talks to windows has to be on their desktop
    let on_it = |act: &(dyn Fn() + Sync)| {
        let desktop = desktop.0 as isize;
        thread::scope(|scope| {
            scope.spawn(|| {
                // SAFETY: this thread has no window, and the desktop lives longer than it.
                unsafe { SetThreadDesktop(HDESK(desktop as *mut _)) }.expect("on it");
                act();
            });
        });
    };
    on_it(&|| {
        let all = walk(&place.unseen, &title, 3, |n, window| {
            if n == 2 {
                // “Start … now” is chosen. This time it stays closed
                // SAFETY: plain messages to a window that is there.
                unsafe {
                    let mut inner = HWND::default();
                    while let Ok(next) =
                        FindWindowExW(Some(window), Some(inner), windows::core::w!("#32770"), None)
                    {
                        inner = next;
                        if let Ok(run) = GetDlgItem(Some(next), 1203) {
                            SendMessageW(run, BM_SETCHECK, Some(WPARAM(0)), None);
                        }
                    }
                }
            }
        });
        for texts in &all {
            println!("page: {texts:?}");
        }
        assert!(
            all[0].iter().any(|text| text.contains("for you alone")),
            "{all:?}"
        );
        assert!(
            all[2].iter().any(|text| text.contains("is ready")),
            "{all:?}"
        );
    });
    assert_eq!(setup.ends(30), Some(0));
    assert!(program.is_file());
    let gone = place.unseen.run(&format!(
        "\"{}\"",
        place.into.join("uninstall.exe").display()
    ));
    on_it(&|| {
        let all = walk(&place.unseen, &format!("Remove {PRODUCT}"), 1, |_, _| {});
        println!("page: {:?}", all[0]);
        assert!(
            all[0].iter().any(|text| text.contains("knows about me")),
            "{all:?}"
        );
        until("it is still there", 60, || !program.exists());
        walk(&place.unseen, &format!("Remove {PRODUCT}"), 1, |_, _| {});
    });
    _ = gone.ends(30);
    until("something is left", 30, || !place.into.exists());
    assert!(
        home.join("desk-settings.json").is_file(),
        "that was not chosen"
    );

    // ---- and with everything that it knows
    place.install("");
    place.remove("/FORGET");
    assert!(!home.exists(), "nothing is known about the user any more");
    _ = fs::remove_dir_all(&target);
}

/// The name under which Windows starts it.
fn xenode_name() -> String {
    PRODUCT
        .chars()
        .filter(|one| one.is_alphanumeric())
        .collect()
}
