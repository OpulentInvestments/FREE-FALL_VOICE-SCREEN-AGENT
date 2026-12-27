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
}
