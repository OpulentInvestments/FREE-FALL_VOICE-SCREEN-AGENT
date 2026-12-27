//! Keys lie in the Credential Manager of Windows and nowhere else. No key is ever shown, logged or put into an error.

use crate::{Trouble, endpoint, foundry, providers::keyless};
use std::{collections::HashMap, sync::RwLock};
use xenode_py::re;

/// Keys that only exist in memory: for tests, so that nothing of the user is read or changed.
static INVENTED: RwLock<Option<HashMap<String, String>>> = RwLock::new(None);

/// From now on only these count, and Windows is not asked.
pub fn invent(keys: &[(&str, &str)]) {
    if let Ok(mut all) = INVENTED.write() {
        *all = Some(
            keys.iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
        );
    }
}

fn target(provider: &str, base: &str) -> String {
    format!("{}/cloud/{provider}/{base}", xenode_home::name())
}

/// The key that is kept in Windows for this provider at this address. "none": it works without one.
pub fn saved(provider: &str, base: &str) -> Result<Option<String>, Trouble> {
    if provider == "foundry" {
        // It signs in with the chosen .env file. Nothing is stored in Windows
        let there = foundry::config(None).and_then(|one| endpoint(provider, &one.base));
        return Ok(there
            .is_ok_and(|one| one == base)
            .then(|| "env-file".to_owned()));
    }
    let kept = match INVENTED.read().ok().and_then(|all| all.clone()) {
        Some(all) => all.get(provider).cloned(),
        None => store::read(&target(provider, base))?,
    };
    Ok(kept.or_else(|| keyless(provider, base).then(|| "none".to_owned())))
}

/// The key to work with: the saved one, or the one in .env.local.
pub fn key(provider: &str, base: &str) -> Result<Option<String>, Trouble> {
    match saved(provider, base)? {
        Some(key) if key != "none" => Ok(Some(key)),
        other => Ok(in_file(provider).or(other)),
    }
}

fn in_file(provider: &str) -> Option<String> {
    xenode_home::key_in_file(provider)
}

pub fn save(provider: &str, base: &str, key: &str) -> Result<(), Trouble> {
    own(provider)?;
    if !re!(r"[!-~]{1,2048}").is(key) {
        return Err(Trouble::refused("Enter a valid API key."));
    }
    if let Ok(mut all) = INVENTED.write()
        && let Some(all) = all.as_mut()
    {
        all.insert(provider.to_owned(), key.to_owned());
        return Ok(());
    }
    store::write(&target(provider, base), key)
}

pub fn remove(provider: &str, base: &str) -> Result<(), Trouble> {
    own(provider)?;
    if let Ok(mut all) = INVENTED.write()
        && let Some(all) = all.as_mut()
    {
        all.remove(provider);
        return Ok(());
    }
    store::remove(&target(provider, base))
}

/// Copies every key whose name begins with `from` to the same name with `to` before it, such as the keys of the app from before. One that is
/// there already is not written over. How many are new, and how many could not be copied. Nobody gets to see one.
pub fn copy_all(from: &str, to: &str) -> (usize, usize) {
    if INVENTED.read().is_ok_and(|all| all.is_some()) {
        return (0, 0);
    }
    let Ok(names) = store::names(from) else {
        return (0, 1);
    };
    let (mut new, mut left) = (0, 0);
    for name in names {
        let target = format!("{to}{}", &name[from.len()..]);
        let copied = store::read(&target).and_then(|there| match there {
            Some(_) => Ok(false),
            None => match store::read(&name)? {
                Some(key) if re!(r"[!-~]{1,2048}").is(&key) => {
                    store::write(&target, &key).map(|()| true)
                }
                _ => Err(Trouble::refused("Enter a valid API key.")),
            },
        });
        match copied {
            Ok(true) => new += 1,
            Ok(false) => {}
            Err(_) => left += 1,
        }
    }
    (new, left)
}

/// What the names of our own keys begin with.
pub fn begins() -> String {
    target("", "").trim_end_matches('/').to_owned() + "/"
}

fn own(provider: &str) -> Result<(), Trouble> {
    if provider == "foundry" {
        return Err(Trouble::refused(
            "Foundry testing uses its .env file, not a saved key.",
        ));
    }
    Ok(())
}

#[cfg(windows)]
mod store {
    use crate::Trouble;
    use windows::{
        Win32::{Foundation::ERROR_NOT_FOUND, Security::Credentials::*},
        core::{Error, HSTRING, PWSTR},
    };

    fn refused(error: &Error) -> Trouble {
        let code = error.code().0 & 0xffff;
        Trouble::refused(&format!(
            "Windows Credential Manager could not complete the operation ({code})."
        ))
    }

    fn missing(error: &Error) -> bool {
        error.code() == ERROR_NOT_FOUND.to_hresult()
    }

    pub fn read(target: &str) -> Result<Option<String>, Trouble> {
        let mut found: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: Windows gives a place that is read once, within its size, and then released.
        unsafe {
            match CredReadW(&HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut found) {
                Ok(()) => {
                    let one = &*found;
                    let bytes = std::slice::from_raw_parts(
                        one.CredentialBlob,
                        one.CredentialBlobSize as usize,
                    );
                    let key = String::from_utf8_lossy(bytes).into_owned();
                    CredFree(found.cast());
                    Ok(Some(key))
                }
                Err(error) if missing(&error) => Ok(None),
                Err(error) => Err(refused(&error)),
            }
        }
    }

    /// The names of all keys that begin like this.
    pub fn names(from: &str) -> Result<Vec<String>, Trouble> {
        let (mut many, mut found) = (0, std::ptr::null_mut());
        let filter = HSTRING::from(format!("{from}*"));
        // SAFETY: Windows gives a list of so many places, which is read once and then released as a whole.
        unsafe {
            match CredEnumerateW(&filter, None, &mut many, &mut found) {
                Ok(()) => {
                    let all = std::slice::from_raw_parts(found, many as usize)
                        .iter()
                        .filter(|one| (***one).Type == CRED_TYPE_GENERIC)
                        .filter_map(|one| (**one).TargetName.to_string().ok())
                        .filter(|name| {
                            name.get(..from.len())
                                .is_some_and(|begin| begin.eq_ignore_ascii_case(from))
                        })
                        .collect();
                    CredFree(found.cast());
                    Ok(all)
                }
                Err(error) if missing(&error) => Ok(Vec::new()),
                Err(error) => Err(refused(&error)),
            }
        }
    }

    pub fn write(target: &str, key: &str) -> Result<(), Trouble> {
        let mut name: Vec<u16> = target.encode_utf16().chain([0]).collect();
        let mut bytes = key.as_bytes().to_vec();
        let one = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: name and bytes live until the call is over.
        let done = unsafe { CredWriteW(&one, 0) };
        bytes.fill(0);
        done.map_err(|error| refused(&error))
    }

    pub fn remove(target: &str) -> Result<(), Trouble> {
        // SAFETY: a plain call.
        match unsafe { CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None) } {
            Err(error) if !missing(&error) => Err(refused(&error)),
            _ => Ok(()),
        }
    }
}

#[cfg(not(windows))]
mod store {
    use crate::Trouble;

    fn nowhere<T>() -> Result<T, Trouble> {
        Err(Trouble::refused(
            "There is no place for keys on this system yet.",
        ))
    }

    pub fn read(_: &str) -> Result<Option<String>, Trouble> {
        nowhere()
    }

    pub fn names(_: &str) -> Result<Vec<String>, Trouble> {
        nowhere()
    }

    pub fn write(_: &str, _: &str) -> Result<(), Trouble> {
        nowhere()
    }

    pub fn remove(_: &str) -> Result<(), Trouble> {
        nowhere()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::store;

    #[test]
    fn windows_keeps_a_key() {
        let target = format!("{}/test/{}", xenode_home::name(), std::process::id());
        assert_eq!(store::read(&target), Ok(None));
        store::write(&target, "abc-123").expect("kept");
        assert_eq!(store::read(&target), Ok(Some("abc-123".into())));
        store::remove(&target).expect("removed");
        assert_eq!(store::read(&target), Ok(None));
        store::remove(&target).expect("it is no mistake to remove what is not there");
    }

    #[test]
    fn keys_of_another_app_are_copied() {
        let place = format!("{}/test/{}", xenode_home::name(), std::process::id());
        let (from, to) = (format!("{place}/old/"), format!("{place}/new/"));
        let old = [
            ("acme/https://a.example/v1", "abc-123"),
            ("ear/wss://b.example", "def-456"),
            ("other/", "one that is here already"),
        ];
        let write = |begin: &str, name: &str, key: &str| {
            store::write(&format!("{begin}{name}"), key).expect("kept")
        };
        for (name, key) in old {
            write(&from, name, key);
        }
        write(&to, "other/", "mine");
        let first = super::copy_all(&from, &to);
        let again = super::copy_all(&from, &to);
        let read = |begin: &str, name: &str| store::read(&format!("{begin}{name}")).expect("read");
        let there = old.map(|(name, _)| (read(&from, name), read(&to, name)));
        for (name, _) in old {
            for begin in [&from, &to] {
                store::remove(&format!("{begin}{name}")).expect("removed");
            }
        }
        assert_eq!((first, again), ((2, 0), (0, 0)));
        let both = |one: &str, two: &str| (Some(one.to_owned()), Some(two.to_owned()));
        assert_eq!(
            there,
            [
                both("abc-123", "abc-123"),
                both("def-456", "def-456"),
                both("one that is here already", "mine"),
            ]
        );
        assert_eq!(store::names(&place), Ok(vec![]), "nothing is left");
    }

    #[test]
    fn our_own_names() {
        let name = xenode_home::name();
        assert_eq!(super::begins(), format!("{name}/cloud/"));
    }
}
