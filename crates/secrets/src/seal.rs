//! Windows seals bytes so that only this user of this PC can open them again.

use std::{io, ptr, slice};
use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
use zeroize::{Zeroize, Zeroizing};

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(), // Windows only reads it
    }
}

/// `key`: without the same one nobody can open it, not even this user. Nothing: there is none.
fn work(bytes: &[u8], key: &[u8], seals: bool) -> io::Result<Zeroizing<Vec<u8>>> {
    let (data, extra) = (blob(bytes), blob(key));
    let extra = (!key.is_empty()).then_some(&raw const extra);
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    // SAFETY: what is handed over lives until the calls are over. Windows gives a place of its own, which is read within its size, wiped and
    // released. A window is never shown.
    unsafe {
        let done = if seals {
            CryptProtectData(
                &data,
                None,
                extra,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &data,
                None,
                extra,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        done.map_err(|why| {
            let code = why.code().0 & 0xffff;
            io::Error::other(format!("Windows did not open it ({code})"))
        })?;
        if out.pbData.is_null() {
            return Ok(Zeroizing::default());
        }
        let place = slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let made = Zeroizing::new(place.to_vec());
        place.zeroize();
        LocalFree(Some(HLOCAL(out.pbData.cast())));
        Ok(made)
    }
}

pub fn seal(bytes: &[u8], key: &[u8]) -> io::Result<Zeroizing<Vec<u8>>> {
    work(bytes, key, true)
}

pub fn open(bytes: &[u8], key: &[u8]) -> io::Result<Zeroizing<Vec<u8>>> {
    work(bytes, key, false)
}
