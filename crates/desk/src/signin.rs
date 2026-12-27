//! What decides whether a person without hands gets into Windows again: read, never changed.
//!
//! Windows lets no app answer its sign-in, its lock screen or its question for administrator permission. This app only says what is switched on,
//! opens the page of the settings where it is switched, and names what it sees.

use std::fmt;
use windows::{
    Win32::{
        Devices::BiometricFramework::{WinBioEnumBiometricUnits, WinBioFree},
        Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, HANDLE, HLOCAL, LocalFree},
        Security::{
            Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER,
            TokenUser,
        },
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Registry::{
                HKEY_LOCAL_MACHINE, REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
            },
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
    },
    core::{HSTRING, PWSTR, Result},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    Voice,
    Face,
    Pin,
    Start,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    On,
    Off,
    /// It cannot be told.
    Unknown,
}

impl fmt::Display for How {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            How::On => "on",
            How::Off => "off",
            How::Unknown => "can't tell",
        })
    }
}

impl From<bool> for How {
    fn from(on: bool) -> How {
        if on { How::On } else { How::Off }
    }
}

impl Point {
    /// As it is said at the beginning of a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Point::Voice => "Voice Access before sign-in",
            Point::Face => "Face",
            Point::Pin => "PIN",
            Point::Start => "Freefall after sign-in",
        }
    }

    /// The page of the settings of Windows on which it is switched.
    pub fn page(self) -> &'static str {
        match self {
            Point::Voice => "ms-settings:easeofaccess-speechrecognition",
            Point::Face | Point::Pin => "ms-settings:signinoptions",
            Point::Start => "ms-settings:startupapps",
        }
    }

    pub fn why(self) -> &'static str {
        match self {
            Point::Voice => {
                "Voice Access lets you type your PIN by voice after a restart. Look for: start voice access before you sign in."
            }
            Point::Face => {
                "With your face you unlock the PC without a word. That needs a camera for Windows Hello."
            }
            Point::Pin => "Voice Access can enter a PIN by numbers, so that nobody hears it.",
            Point::Start => "Then I start by myself after you sign in.",
        }
    }
}

pub const UAC: &str = "Windows is asking for administrator permission. I can't answer that. If Voice Access is on, try “show numbers”. Otherwise somebody has to press the button there. I'll wait.";

const FACES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\WinBiometric\AccountInfo";
const PINS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\Credential Providers\{D6886603-9D2F-4EB2-B667-1971041FA96B}";
const ACCESS: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Accessibility";

/// A number under this name for the whole PC. None: there is none.
fn number(path: &str, name: &str) -> Result<Option<u32>> {
    let (mut value, mut many) = (0u32, 4u32);
    // SAFETY: Windows writes at most the four bytes of the number.
    let done = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(path),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut many),
        )
    };
    if done == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    done.ok()?;
    Ok(Some(value))
}

fn text(path: &str, name: &str) -> Result<String> {
    let mut letters = [0u16; 2048];
    let mut many = size_of_val(&letters) as u32;
    let mut kind = REG_VALUE_TYPE::default();
    // SAFETY: Windows writes at most as many bytes as it is told that there are.
    let done = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(path),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            Some(&mut kind),
            Some(letters.as_mut_ptr().cast()),
            Some(&mut many),
        )
    };
    if done == ERROR_FILE_NOT_FOUND {
        return Ok(String::new());
    }
    done.ok()?;
    let end = letters
        .iter()
        .position(|one| *one == 0)
        .unwrap_or(letters.len());
    Ok(String::from_utf16_lossy(&letters[..end]))
}

/// The security identifier of whoever is signed in: Windows keeps faces and PINs under it.
fn person() -> Result<String> {
    // SAFETY: the token is closed and the text released before the end. The buffer is large enough for any identifier, and lies as the
    // structure in it needs it.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let mut data = [0u64; 32];
        let mut size = 0;
        let found = GetTokenInformation(
            token,
            TokenUser,
            Some(data.as_mut_ptr().cast()),
            size_of_val(&data) as u32,
            &mut size,
        );
        _ = CloseHandle(token);
        found?;
        let user = &*data.as_ptr().cast::<TOKEN_USER>();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text)?;
        let name = text.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(text.0.cast())));
        Ok(name)
    }
}

/// Whether there is a sensor for Windows Hello face.
fn camera() -> bool {
    let (mut units, mut many) = (std::ptr::null_mut(), 0);
    // SAFETY: Windows gives a list that is released at once. Only its length counts.
    unsafe {
        if WinBioEnumBiometricUnits(2, &mut units, &mut many).is_err() {
            return false;
        }
        _ = WinBioFree(units.cast());
    }
    many > 0
}

fn face() -> Result<How> {
    let kinds = number(&format!(r"{FACES}\{}", person()?), "EnrolledFactors")?;
    Ok(match kinds {
        Some(kinds) => (kinds & 2 != 0).into(),
        None if camera() => How::Unknown,
        None => How::Off,
    })
}

fn pin() -> Result<How> {
    let there = number(&format!(r"{PINS}\{}", person()?), "LogonCredsAvailable")?;
    Ok(match there {
        Some(0) => How::Off,
        Some(1) => How::On,
        _ => How::Unknown,
    })
}

/// What is ready for the next sign-in. `starts`: whether Windows starts the app. Only reads.
pub fn check(starts: Option<bool>) -> Vec<(Point, How)> {
    let voice = text(ACCESS, "Configuration")
        .map(|text| How::from(text.to_lowercase().contains("voiceaccess")));
    vec![
        (Point::Voice, voice.unwrap_or(How::Unknown)),
        (Point::Face, face().unwrap_or(How::Unknown)),
        (Point::Pin, pin().unwrap_or(How::Unknown)),
        (Point::Start, starts.map_or(How::Unknown, How::from)),
    ]
}

/// Whether Windows asks for administrator permission right now: only then its program for that runs.
pub fn prompted() -> bool {
    // SAFETY: the list is closed before the end, and each entry has the size that Windows is told.
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut one = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(all, &mut one).is_ok();
        let mut found = false;
        while more && !found {
            let end = one
                .szExeFile
                .iter()
                .position(|letter| *letter == 0)
                .unwrap_or(0);
            found =
                String::from_utf16_lossy(&one.szExeFile[..end]).eq_ignore_ascii_case("consent.exe");
            more = Process32NextW(all, &mut one).is_ok();
        }
        _ = CloseHandle(all);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_only_reads_and_always_answers() {
        let all = check(Some(true));
        assert_eq!(all.len(), 4);
        assert_eq!(all[3], (Point::Start, How::On));
        assert!(person().is_ok_and(|one| one.starts_with("S-1-")));
        assert!(!prompted());
    }
}
