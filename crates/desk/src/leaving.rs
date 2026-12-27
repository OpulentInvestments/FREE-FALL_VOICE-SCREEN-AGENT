//! Leaving: before a new version takes its place, and when the app is removed. The installer starts the program with one of these words, because
//! only the app itself knows how to end without breaking anything off, and what belongs to it.

use crate::{
    app::mark,
    system::{APPROVED, RUN, command, units, value},
};
use std::{
    fs, thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::Credentials::{CREDENTIALW, CredDeleteW, CredEnumerateW, CredFree},
        System::{
            Diagnostics::ToolHelp::*,
            Registry::{HKEY_CURRENT_USER, RegDeleteKeyValueW},
            Threading::*,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

/// End the app that runs from this program.
pub const QUIT: &str = "--quit";
/// The same, because it is removed: Windows does not start it any more.
pub const LEAVE: &str = "--leave";
/// With `LEAVE`: throw away everything that it knows about the user.
pub const FORGET: &str = "--forget";

/// So long it has to end by itself, and so long somebody waits when nobody has heard the question.
const POLITE: Duration = Duration::from_secs(12);
const SILENT: Duration = Duration::from_secs(2);

/// The file that a process runs from.
fn image(process: HANDLE) -> Option<String> {
    let mut name = [0u16; 1024];
    let mut many = name.len() as u32;
    // SAFETY: Windows writes at most as many letters as it is told that there are.
    unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(name.as_mut_ptr()),
            &mut many,
        )
    }
    .ok()?;
    Some(String::from_utf16_lossy(&name[..many as usize]).to_lowercase())
}

/// All other processes that run from this very file. One with the same name in another folder is none of ours.
fn others() -> Vec<u32> {
    // SAFETY: plain calls. Each handle is closed again.
    unsafe {
        let Some(own) = image(GetCurrentProcess()) else {
            return Vec::new();
        };
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let mut one = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let (mut found, mut goes_on) = (Vec::new(), Process32FirstW(all, &mut one).is_ok());
        while goes_on {
            let number = one.th32ProcessID;
            if number != GetCurrentProcessId()
                && let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, number)
            {
                if image(process).as_deref() == Some(&own) {
                    found.push(number);
                }
                _ = CloseHandle(process);
            }
            goes_on = Process32NextW(all, &mut one).is_ok();
        }
        _ = CloseHandle(all);
        found
    }
}

fn gone_within(wait: Duration) -> bool {
    let end = Instant::now() + wait;
    loop {
        if others().is_empty() {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Ask the app to end, and wait until nothing runs from this program any more. Whoever does not listen is ended. False: somebody is still there.
pub fn quit() -> bool {
    let name = HSTRING::from(format!("{}Quit", mark()));
    // SAFETY: plain calls. The handle is closed again.
    let asked = unsafe {
        OpenEventW(EVENT_MODIFY_STATE, false, &name).is_ok_and(|event| {
            let asked = SetEvent(event).is_ok();
            _ = CloseHandle(event);
            asked
        })
    };
    if gone_within(if asked { POLITE } else { SILENT }) {
        return true;
    }
    for number in others() {
        // SAFETY: plain calls for a process that runs from our own file. The handle is closed again.
        unsafe {
            if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, number) {
                _ = TerminateProcess(process, 1);
                _ = CloseHandle(process);
            }
        }
    }
    gone_within(SILENT)
}

/// The app is removed from this PC. `forget`: with everything that it knows. False: something could not be done.
pub fn leave(forget: bool) -> bool {
    let ended = quit();
    starts_no_more();
    (!forget || self::forget()) && ended
}

/// Windows does not start this program any more. One in another folder stays as it is.
fn starts_no_more() {
    let name = HSTRING::from(xenode_home::name());
    let name = PCWSTR(name.as_ptr());
    let set = value(RUN, name).ok().flatten().map(|bytes| units(&bytes));
    if set.is_some() && set == command().ok() {
        for path in [RUN, APPROVED] {
            // SAFETY: the name lives until the call is over.
            _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, path, name) };
        }
    }
}

/// Everything that it knows about the user: the folder with settings, memory, passwords and logs, and the keys in the Credential Manager.
fn forget() -> bool {
    let folder = xenode_home::folder();
    // Only a folder that can be nobody else's
    let ours = std::env::var_os("XENODE_HOME").is_some()
        || folder
            .file_name()
            .is_some_and(|one| *one == *xenode_home::name());
    let empty = !folder.exists() || ours && fs::remove_dir_all(&folder).is_ok();
    // One with a folder of its own has no keys of its own: these are those of the usual one
    let keys = std::env::var_os("XENODE_HOME").is_some() || forget_keys(&xenode_home::name());
    empty && keys
}

/// Take away all keys whose name begins with this one and a slash.
fn forget_keys(name: &str) -> bool {
    let (mut many, mut found) = (0, std::ptr::null_mut::<*mut CREDENTIALW>());
    let filter = HSTRING::from(format!("{name}/*"));
    // SAFETY: Windows gives a list of so many places, which is read once and then released as a whole.
    unsafe {
        if CredEnumerateW(&filter, None, &mut many, &mut found).is_err() {
            return true; // there are none
        }
        let mut all = true;
        for one in std::slice::from_raw_parts(found, many as usize) {
            all &= CredDeleteW((**one).TargetName, (**one).Type, None).is_ok();
        }
        CredFree(found.cast());
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Security::Credentials::*;

    fn keep(name: &str) {
        let mut name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut key = *b"abc-123";
        let one = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            CredentialBlobSize: key.len() as u32,
            CredentialBlob: key.as_mut_ptr(),
            Persist: CRED_PERSIST_SESSION,
            ..Default::default()
        };
        // SAFETY: all of it lives until the call is over.
        unsafe { CredWriteW(&one, 0) }.expect("kept");
    }

    fn there(name: &str) -> bool {
        let mut found = std::ptr::null_mut();
        // SAFETY: what Windows gives is released at once.
        unsafe {
            let there =
                CredReadW(&HSTRING::from(name), CRED_TYPE_GENERIC, None, &mut found).is_ok();
            if there {
                CredFree(found.cast());
            }
            there
        }
    }

    #[test]
    fn only_its_own_keys_go() {
        let own = format!("XenodeTest{}", std::process::id());
        let other = format!("{own}Other/cloud/acme");
        let mine = [format!("{own}/cloud/acme"), format!("{own}/ear/b")];
        for name in mine.iter().chain([&other]) {
            keep(name);
        }
        assert!(forget_keys(&own));
        assert_eq!(mine.map(|name| there(&name)), [false, false]);
        assert!(there(&other));
        assert!(forget_keys(&format!("{own}Other")));
        assert!(!there(&other));
        assert!(forget_keys(&own), "it is no mistake when there are none");
    }

    #[test]
    fn it_finds_itself_only_in_its_own_file() {
        assert!(others().is_empty());
    }
}
