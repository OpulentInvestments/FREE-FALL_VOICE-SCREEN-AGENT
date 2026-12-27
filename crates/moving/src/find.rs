//! Where the old app is: Windows starts it, it runs, or its folder lies near this program.

use crate::{Before, Old, Taken, bring, take};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};
use windows::{
    Wdk::System::Threading::{NtQueryInformationProcess, PROCESSINFOCLASS},
    Win32::{
        Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, HANDLE, UNICODE_STRING},
        System::{
            Com::{
                CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            },
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Registry::{HKEY_CURRENT_USER, REG_BINARY, RRF_RT_ANY, RegGetValueW, RegSetKeyValueW},
            SystemInformation::GetSystemTimeAsFileTime,
            Threading::{
                OpenMutexW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
                SYNCHRONIZATION_SYNCHRONIZE,
            },
        },
        UI::Shell::{
            FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
            SIGDN_FILESYSPATH,
        },
    },
    core::HSTRING,
};
use xenode_cloud::keys;
use xenode_py::re;

/// What starts the old app.
const SCRIPT: &str = "FreefallDesk.pyw";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// An invented old app for tests, in this folder: `app`, `data`, and `names.json` with the names that Windows knows it by.
pub const INVENTED: &str = "XENODE_OLD";

/// The names that Windows knows the old app by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    /// Its folder with the things of the user.
    folder: String,
    /// Its keys begin with this.
    keys: String,
    /// It has this for as long as it runs.
    alone: String,
    /// Among the programs that Windows starts.
    run: String,
    approved: String,
    entry: String,
}

impl Default for Names {
    fn default() -> Names {
        Names {
            folder: "FreefallLocal".into(),
            keys: "FreefallLocal/cloud/".into(),
            alone: "FreefallDeskSingleton".into(),
            run: RUN.into(),
            approved: APPROVED.into(),
            entry: "FreefallDesk".into(),
        }
    }
}

/// The old app on this PC.
pub struct Real {
    names: Names,
    /// The folder of an invented one.
    invented: Option<PathBuf>,
    /// Whoever has a folder of their own for a test does not meet the app of the user.
    hidden: bool,
}

impl Default for Real {
    fn default() -> Real {
        Real::new()
    }
}

impl Real {
    pub fn new() -> Real {
        match std::env::var_os(INVENTED) {
            Some(folder) => Real::invented(folder.into()),
            None => Real {
                names: Names::default(),
                invented: None,
                hidden: std::env::var_os("XENODE_HOME").is_some(),
            },
        }
    }

    /// For tests: everything of it lies in this folder.
    pub fn invented(folder: PathBuf) -> Real {
        let told = xenode_home::read_json(&folder.join("names.json")).unwrap_or_default();
        let name = |name: &str| told[name].as_str().unwrap_or_default().to_owned();
        Real {
            names: Names {
                folder: "data".into(),
                keys: name("keys"),
                alone: name("alone"),
                run: name("run"),
                approved: name("approved"),
                entry: name("entry"),
            },
            invented: Some(folder),
            hidden: false,
        }
    }
}

/// Whether the old app lies in this folder.
pub fn is_it(folder: &Path) -> bool {
    folder.join(SCRIPT).is_file()
}

/// Its folder out of a command line that starts it.
pub fn folder_in(line: &str) -> Option<PathBuf> {
    let found = re!(
        r#""([^"]+)[\\/]FreefallDesk\.pyw"|([^\s"]+)[\\/]FreefallDesk\.pyw"#,
        "i"
    )
    .search(line)?;
    Some(PathBuf::from(if found.has(1) {
        found.g(1)
    } else {
        found.g(2)
    }))
}

/// Near this program: in one of the folders above it, or beside one of them.
pub fn near(program: &Path) -> Option<PathBuf> {
    program.ancestors().find_map(|above| {
        let beside = ["", "FreefallLocal", "Freefall"].map(|name| above.join(name));
        beside.into_iter().find(|one| is_it(one))
    })
}

/// The folders with the things of the user, the one that was used last at the front. When a program from the Store has started the old app,
/// Windows has put its files aside, into the folder of that program.
pub fn data(local: &Path, name: &str) -> Vec<PathBuf> {
    let packages = fs::read_dir(local.join("Packages"));
    let aside = packages
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.path().join("LocalCache").join("Local").join(name));
    let used = |folder: &Path| -> Option<SystemTime> {
        [
            "memory.json",
            "words.txt",
            "habits.json",
            "logins.bin",
            "ear.json",
        ]
        .iter()
        .filter_map(|file| fs::metadata(folder.join(file)).ok()?.modified().ok())
        .max()
    };
    let mut all: Vec<(SystemTime, PathBuf)> = std::iter::once(local.join(name))
        .chain(aside)
        .filter_map(|one| Some((used(&one)?, one)))
        .collect();
    all.sort_by_key(|one| std::cmp::Reverse(one.0));
    all.into_iter().map(|one| one.1).collect()
}

/// A value of this user's part of the registry, as bytes.
fn value(path: &str, name: &str) -> Option<Vec<u8>> {
    let (path, name, mut many) = (HSTRING::from(path), HSTRING::from(name), 0);
    let ask = |to: Option<*mut u8>, many: &mut u32| {
        // SAFETY: Windows writes at most as many bytes as it is told that there are.
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &path,
                &name,
                RRF_RT_ANY,
                None,
                to.map(|one| one.cast()),
                Some(many),
            )
        }
    };
    ask(None, &mut many).ok().ok()?;
    let mut bytes = vec![0; many as usize];
    ask(Some(bytes.as_mut_ptr()), &mut many).ok().ok()?;
    bytes.truncate(many as usize);
    Some(bytes)
}

/// How Windows starts it.
fn entry(names: &Names) -> Option<String> {
    let bytes = value(&names.run, &names.entry)?;
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|two| u16::from_le_bytes(*two))
        .collect();
    let line = String::from_utf16_lossy(units.split(|one| *one == 0).next().unwrap_or_default());
    Some(line).filter(|line| !line.is_empty())
}

/// Closes what Windows has given.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: it is ours, and nobody uses it any more.
        unsafe { _ = CloseHandle(self.0) };
    }
}

/// How a process of this user was started.
fn command_line(process: u32) -> Option<String> {
    // SAFETY: Windows writes at most as many bytes as the buffer has. What it writes is a UNICODE_STRING, whose text lies in the same buffer.
    unsafe {
        let process = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?);
        let mut bytes = vec![0u64; 9000]; // a line has at most 32,767 letters
        let size = size_of_val(bytes.as_slice()) as u32;
        let line = PROCESSINFOCLASS(60); // ProcessCommandLineInformation
        NtQueryInformationProcess(process.0, line, bytes.as_mut_ptr().cast(), size, &mut 0)
            .ok()
            .ok()?;
        let text = &*bytes.as_ptr().cast::<UNICODE_STRING>();
        let (begin, end) = (
            bytes.as_ptr() as usize,
            bytes.as_ptr() as usize + size as usize,
        );
        let at = text.Buffer.0 as usize;
        let many = text.Length as usize;
        if at < begin || at + many > end {
            return None;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(
            text.Buffer.0,
            many / 2,
        )))
    }
}

/// The command lines of all programs with one of these names.
pub fn command_lines(programs: &[&str]) -> Vec<String> {
    let mut all = vec![];
    // SAFETY: the list is read one by one, and the structure knows its size.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return all;
        };
        let list = Handle(list);
        let mut one = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut goes_on = Process32FirstW(list.0, &mut one).is_ok();
        while goes_on {
            let end = one.szExeFile.iter().position(|one| *one == 0).unwrap_or(0);
            let name = String::from_utf16_lossy(&one.szExeFile[..end]).to_lowercase();
            if programs.contains(&name.as_str()) {
                all.extend(command_line(one.th32ProcessID));
            }
            goes_on = Process32NextW(list.0, &mut one).is_ok();
        }
    }
    all
}

/// The user shows a folder.
fn folder(title: &str) -> windows::core::Result<Option<PathBuf>> {
    // SAFETY: COM is there on this thread until the end, and everything given to the dialog lives until it is closed.
    unsafe {
        let there = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let shown = (|| {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            dialog.SetTitle(&HSTRING::from(title))?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            if dialog.Show(None).is_err() {
                return Ok(None); // closed without a choice
            }
            let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let folder = name.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(name.0.cast()));
            Ok(folder)
        })();
        if there {
            CoUninitialize();
        }
        shown
    }
}

impl Before for Real {
    fn find(&self) -> Option<Old> {
        if self.hidden {
            return None;
        }
        let known = xenode_home::elsewhere().into_iter().find(|one| is_it(one));
        let started = || {
            entry(&self.names)
                .as_deref()
                .and_then(folder_in)
                .filter(|one| is_it(one))
        };
        let old = match &self.invented {
            Some(place) => Old {
                app: known
                    .or_else(started)
                    .or_else(|| Some(place.join("app")).filter(|one| is_it(one))),
                data: data(place, &self.names.folder),
                keys: self.names.keys.clone(),
            },
            None => {
                let runs = || {
                    let lines = command_lines(&["pythonw.exe", "python.exe"]);
                    let mut folders = lines.iter().filter_map(|line| folder_in(line));
                    folders.find(|one| is_it(one))
                };
                let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
                Old {
                    app: known
                        .or_else(started)
                        .or_else(runs)
                        .or_else(|| near(&xenode_home::beside())),
                    data: local
                        .map(|one| data(&one, &self.names.folder))
                        .unwrap_or_default(),
                    keys: self.names.keys.clone(),
                }
            }
        };
        (old.app.is_some() || !old.data.is_empty()).then_some(old)
    }

    fn runs(&self) -> bool {
        if self.hidden || self.names.alone.is_empty() {
            return false;
        }
        let name = HSTRING::from(self.names.alone.as_str());
        // SAFETY: a plain question. The handle is closed at once.
        unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name) }
            .map(Handle)
            .is_ok()
    }

    fn starts(&self) -> bool {
        if self.hidden || entry(&self.names).is_none() {
            return false;
        }
        // The list of startup apps in the task manager can switch it off
        let off = value(&self.names.approved, &self.names.entry);
        !off.is_some_and(|bytes| bytes.first().is_some_and(|one| one & 1 == 1))
    }

    fn rests(&self) -> io::Result<()> {
        if self.hidden || self.names.entry.is_empty() {
            return Ok(());
        }
        // SAFETY: a plain question.
        let now = unsafe { GetSystemTimeAsFileTime() };
        let mut off = vec![3, 0, 0, 0]; // as the task manager writes it: off, and since when
        off.extend(now.dwLowDateTime.to_le_bytes());
        off.extend(now.dwHighDateTime.to_le_bytes());
        let (path, name) = (
            HSTRING::from(self.names.approved.as_str()),
            HSTRING::from(self.names.entry.as_str()),
        );
        // SAFETY: the bytes live until the call is over, and the size is theirs.
        let done = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &path,
                &name,
                REG_BINARY.0,
                Some(off.as_ptr().cast()),
                off.len() as u32,
            )
        };
        if done == ERROR_FILE_NOT_FOUND {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(done.ok()?)
    }

    fn take(&self, old: &Old) -> Taken {
        take(old, &keys::begins())
    }

    fn borrowed(&self, old: &Old) -> u64 {
        old.app.as_deref().map_or(0, bring::borrowed)
    }

    fn bring(&self, old: &Old) -> io::Result<()> {
        old.app.as_deref().map_or(Ok(()), bring::bring)
    }

    fn choose(&self, title: &str) -> Option<Option<PathBuf>> {
        let folder = folder(title).ok().flatten()?;
        // Whoever shows a folder in it, or the one above it, means it as well
        Some(near(&folder))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_line_tells_the_folder() {
        for (line, folder) in [
            (
                r#""C:\Programs\pythonw.exe" "D:\My apps\Old one\FreefallDesk.pyw""#,
                Some(r"D:\My apps\Old one"),
            ),
            (
                r#""C:\p\pythonw.exe" "D:\one\freefalldesk.PYW" --watched"#,
                Some(r"D:\one"),
            ),
            (r"pythonw D:\one\FreefallDesk.pyw", Some(r"D:\one")),
            (r"pythonw D:/one/FreefallDesk.pyw --plain", Some("D:/one")),
            (r"pythonw FreefallDesk.pyw", None),
            (r"pythonw D:\one\other.pyw", None),
            ("", None),
        ] {
            assert_eq!(folder_in(line), folder.map(PathBuf::from), "{line}");
        }
    }

    #[test]
    fn a_program_tells_how_it_was_started() {
        let own = std::env::current_exe().expect("a program");
        let name = own
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .to_lowercase();
        let lines = command_lines(&[&name]);
        assert!(
            lines
                .iter()
                .any(|line| line.to_lowercase().contains(name.trim_end_matches(".exe"))),
            "{lines:?}"
        );
        assert_eq!(command_line(0), None, "nobody may ask this one");
    }
}
